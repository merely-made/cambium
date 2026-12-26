use crate::carry::{Carry, CarryStep, HELD_ATTRIBUTE};
use crate::component::{ComponentView, component};
use crate::{
    Action, FOCUS_FOR_ATTRIBUTE, FocusWithin, GenetCtx, GenetElement, HoverEvent, KeyEvent, NamedKey,
    OptionalAction, PointerArea, PointerEvent, Propagation, ValueEvent, View, el, focusable,
    on_focus_within, on_hover, on_key, on_pointer, on_value, part, with_ids,
};

pub const RESIZE_HANDLE_CSS: &str = r#"
.resize-handle {
    border: 0;
    bottom: 0;
    cursor: nwse-resize;
    pointer-events: auto;
    position: absolute;
    inset-inline-end: 0;
    touch-action: none;
    user-select: none;
}
.resize-handle:dir(rtl) {
    cursor: nesw-resize;
}
.resize-handle:focus-within {
    outline: 2px solid currentColor;
    outline-offset: 1px;
}
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResizeBounds {
    pub min_width: u32,
    pub min_height: u32,
    pub max_width: u32,
    pub max_height: u32,
    pub step: u32,
}

impl ResizeBounds {
    pub fn new(min_width: u32, min_height: u32, max_width: u32, max_height: u32) -> Self {
        Self {
            min_width,
            min_height,
            max_width,
            max_height,
            step: 16,
        }
    }

    #[must_use]
    pub fn with_step(mut self, step: u32) -> Self {
        self.step = step.max(1);
        self
    }

    pub fn clamp(self, width: f32, height: f32) -> (u32, u32) {
        let (min_width, max_width) = ordered(self.min_width, self.max_width);
        let (min_height, max_height) = ordered(self.min_height, self.max_height);
        (
            width.round().clamp(min_width as f32, max_width as f32) as u32,
            height.round().clamp(min_height as f32, max_height as f32) as u32,
        )
    }
}

fn ordered(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeHandleEvent {
    Resize { width: u32, height: u32 },
    ResizeEnd { width: u32, height: u32 },
}

impl ResizeHandleEvent {
    pub fn size(self) -> (u32, u32) {
        match self {
            Self::Resize { width, height } | Self::ResizeEnd { width, height } => (width, height),
        }
    }
}

impl Action for ResizeHandleEvent {}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Handle {
    size: (u32, u32),
    bounds: ResizeBounds,
    label: String,
}

struct Grip {
    size: (u32, u32),
    carry: Carry,
    /// Where the pointer took it, and the size that it had there.
    from: ((f32, f32), (u32, u32)),
}

impl Grip {
    fn follow(&mut self, at: (f32, f32), bounds: ResizeBounds) -> ResizeHandleEvent {
        let (start, (width, height)) = self.from;
        self.size = bounds.clamp(
            width as f32 + at.0 - start.0,
            height as f32 + at.1 - start.1,
        );
        self.resized()
    }

    fn put_back(&mut self) -> ResizeHandleEvent {
        self.size = self.from.1;
        self.ended()
    }

    fn resized(&self) -> ResizeHandleEvent {
        let (width, height) = self.size;
        ResizeHandleEvent::Resize { width, height }
    }

    fn ended(&self) -> ResizeHandleEvent {
        let (width, height) = self.size;
        ResizeHandleEvent::ResizeEnd { width, height }
    }
}

/// Where the pointer is, across from the side that stays put. The handle moves along with what it
/// resizes, so its own coordinates serve only if there are no others.
fn place(
    prop: &Propagation,
    local: (f32, f32),
    size: (f32, f32),
    area: Option<PointerArea>,
) -> (f32, f32) {
    let ((x, y), (width, _)) = area.map_or((local, size), |area| (area.local, area.size));
    (prop.from_start(x, width), y)
}

impl Handle {
    fn pointer(&self, grip: &mut Grip, event: PointerEvent) -> Option<ResizeHandleEvent> {
        let step = grip.carry.pointer(&event)?;
        event.prop.prevent_default();
        let at = place(&event.prop, event.local, event.size, event.area);
        match step {
            CarryStep::Touched => {
                grip.from = (at, grip.size);
                None
            },
            CarryStep::TakenUp => None,
            CarryStep::Moved => Some(grip.follow(at, self.bounds)),
            CarryStep::PutDown => Some(grip.ended()),
            CarryStep::PutBack => Some(grip.put_back()),
        }
    }

    fn key(&self, grip: &mut Grip, event: &KeyEvent) -> Option<ResizeHandleEvent> {
        let key = event.reading_key()?;
        let bounds = self.bounds;
        let (width, height) = (grip.size.0 as f32, grip.size.1 as f32);
        let step = bounds.step.max(1) as f32;
        let size = match key {
            _ if event.is_shortcut() => return None,
            NamedKey::ArrowLeft => (width - step, height),
            NamedKey::ArrowRight => (width + step, height),
            NamedKey::ArrowUp => (width, height - step),
            NamedKey::ArrowDown => (width, height + step),
            NamedKey::Home => (bounds.min_width as f32, bounds.min_height as f32),
            NamedKey::End => (bounds.max_width as f32, bounds.max_height as f32),
            NamedKey::Escape if grip.carry.let_go() => {
                event.prevent_default();
                return Some(grip.put_back());
            },
            NamedKey::Enter | NamedKey::Space if grip.carry.let_go() => {
                event.prevent_default();
                return Some(grip.ended());
            },
            _ => return None,
        };
        event.prevent_default();
        grip.size = bounds.clamp(size.0, size.1);
        Some(grip.resized())
    }

    /// One of the two lengths, which assistive technology reads and sets by itself.
    fn side(&self, grip: &Grip, side: Side) -> ComponentView<Grip, ResizeHandleEvent> {
        let bounds = self.bounds;
        let (name, now, (min, max)) = match side {
            Side::Width => (
                "Width",
                grip.size.0,
                ordered(bounds.min_width, bounds.max_width),
            ),
            Side::Height => (
                "Height",
                grip.size.1,
                ordered(bounds.min_height, bounds.max_height),
            ),
        };
        // One Tab stop is enough, as the keys do the same on both.
        let (stop, part_name) = match side {
            Side::Width => ("0", WIDTH_PART),
            Side::Height => ("-1", "height"),
        };
        let slider = el("div", ())
            .attr("class", "resize-handle-side")
            .attr("id", part(part_name))
            .attr("role", "slider")
            .attr("aria-label", name)
            .attr("aria-valuemin", min.to_string())
            .attr("aria-valuemax", max.to_string())
            .attr("aria-valuenow", now.to_string())
            .attr("aria-valuetext", format!("{now} pixels"))
            .attr("data-cambium-set-value", "true")
            .attr("data-cambium-step", bounds.step.max(1).to_string())
            .attr("tabindex", stop)
            .attr("style", format!("{ROOM}pointer-events:none;"));
        Box::new(on_value(
            focusable(slider),
            move |grip: &mut Grip, event: ValueEvent| {
                let value = Some(event.value as f32).filter(|value| value.is_finite())?;
                let (width, height) = (grip.size.0 as f32, grip.size.1 as f32);
                grip.size = match side {
                    Side::Width => bounds.clamp(value, height),
                    Side::Height => bounds.clamp(width, value),
                };
                Some(grip.resized())
            },
        ))
    }

    fn view(&self, grip: &Grip) -> ComponentView<Grip, ResizeHandleEvent> {
        let mut handle = el(
            "div",
            (
                el("div", ()).attr("style", ROOM),
                self.side(grip, Side::Width),
                self.side(grip, Side::Height),
                grip.carry.cover(),
            ),
        )
        .attr("class", "resize-handle")
        .attr("role", "group")
        .attr("aria-label", self.label.clone())
        .attr("data-resize-width", grip.size.0.to_string())
        .attr("data-resize-height", grip.size.1.to_string())
        .attr(FOCUS_FOR_ATTRIBUTE, part(WIDTH_PART))
        .attr(
            "style",
            "position:absolute;inset-inline-end:0;bottom:0;width:18px;height:18px;",
        );
        if grip.carry.is_moving() {
            handle = handle.attr(HELD_ATTRIBUTE, "");
        }
        let (dragged, keyed, bounds) = (self.clone(), self.clone(), self.bounds);
        let handle = on_pointer(handle, move |grip: &mut Grip, event: PointerEvent| {
            dragged.pointer(grip, event)
        });
        let handle = on_hover(handle, move |grip: &mut Grip, event: HoverEvent| {
            let follows = grip.carry.follows(&event);
            let at = place(&event.prop, event.local, event.size, event.area);
            follows.then(|| grip.follow(at, bounds))
        });
        let handle = on_key(handle, move |grip: &mut Grip, event: KeyEvent| {
            keyed.key(grip, &event)
        });
        let handle = on_focus_within(
            handle.focusable(false),
            |grip: &mut Grip, focus: FocusWithin| {
                let left = !focus.within && grip.carry.let_go();
                left.then(|| grip.ended())
            },
        );
        Box::new(with_ids(handle))
    }
}

const WIDTH_PART: &str = "width";

/// Where the pointer can take the handle, which is more than the handle's own mark.
const ROOM: &str = "bottom:0;height:24px;position:absolute;inset-inline-end:0;width:24px;";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Width,
    Height,
}

/// A corner that resizes what it lies on. The pointer drags it, or takes it up with one press and
/// puts it down with the next; Escape puts it back. The arrow keys move it, and Home and End take
/// it to the smallest and the largest size. Width and height are values of their own for assistive
/// technology.
pub fn resize_handle<State, A, Output, F>(
    size: (u32, u32),
    bounds: ResizeBounds,
    label: impl Into<String>,
    on_resize: F,
) -> impl View<State, A, GenetCtx, Element = GenetElement>
where
    State: 'static,
    A: 'static,
    Output: OptionalAction<A> + 'static,
    F: Fn(&mut State, ResizeHandleEvent) -> Output + 'static,
{
    component(
        Handle {
            size: bounds.clamp(size.0 as f32, size.1 as f32),
            bounds,
            label: label.into(),
        },
        |handle: &Handle| Grip {
            size: handle.size,
            carry: Carry::Free,
            from: ((0.0, 0.0), handle.size),
        },
        |_: &Handle, next: &Handle, grip: &mut Grip| grip.size = next.size,
        Handle::view,
        on_resize,
    )
}

#[cfg(test)]
mod tests;
