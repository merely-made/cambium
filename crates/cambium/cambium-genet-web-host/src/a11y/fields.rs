//! Fields that the browser itself can edit, so that its input methods, keyboards, menus and
//! readers work in them. The app's field stays the one that counts: each of these is shown what
//! the app's field says, and what the browser does in one is handed on by `events::fields`.
use super::*;
use crate::field_text::{
    Change, byte_at, change, from_app, held_text, replacement, to_app, units_at,
};
use crate::mirror::FieldKind;
use cambium_rootstock::{CaretPosition, CaretSelection, Host, meristem_bounds::RootView};
use std::ops::Range;
use wasm_bindgen::JsValue;
use web_sys::{EventTarget, HtmlInputElement, HtmlTextAreaElement};

/// Taken over from the painted field, so that lines break and letters lie about where they do
/// there.
const LOOK: [&str; 19] = [
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "line-height",
    "letter-spacing",
    "text-align",
    "text-indent",
    "direction",
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
    "border-top-width",
    "border-right-width",
    "border-bottom-width",
    "border-left-width",
    "white-space-collapse",
    "text-wrap-mode",
];
pub(super) const PLAIN: &str = "appearance:none;box-sizing:border-box;background:none;outline:none;\
                     resize:none;overflow:hidden;border:0 solid transparent;";

#[derive(Clone)]
enum Control {
    Line(HtmlInputElement),
    Lines(HtmlTextAreaElement),
}

/// What a field holds, with places in UTF-16 units.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Held {
    pub text: String,
    pub selected: Option<Selected>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Selected {
    start: u32,
    end: u32,
    /// The caret is at the start.
    backward: bool,
}

impl Held {
    fn byte_at(&self, place: impl Fn(Selected) -> u32) -> usize {
        self.selected
            .map_or(self.text.len(), |it| byte_at(&self.text, place(it)))
    }

    pub fn caret(&self) -> usize {
        self.byte_at(|it| if it.backward { it.start } else { it.end })
    }

    pub fn range(&self) -> Range<usize> {
        self.byte_at(|it| it.start)..self.byte_at(|it| it.end)
    }

    /// How this came from what was there `before`.
    pub fn since(&self, before: &Held) -> Option<Change<'_>> {
        replacement(&before.text, &self.text, before.range())
            .or_else(|| change(&before.text, &self.text, self.caret()))
    }

    /// The same selection in the text of an app's field, which this shows.
    pub fn selection_in(&self, app: &str) -> CaretSelection {
        let CaretSelection { anchor, focus } =
            Self::selection_over(Self::range_in(app, self.range()));
        match self.selected {
            Some(Selected { backward: true, .. }) => CaretSelection {
                anchor: focus,
                focus: anchor,
            },
            _ => CaretSelection { anchor, focus },
        }
    }

    pub fn range_in(app: &str, range: Range<usize>) -> Range<usize> {
        to_app(app, range.start)..to_app(app, range.end)
    }

    pub fn selection_over(range: Range<usize>) -> CaretSelection {
        let at = |byte| CaretPosition {
            byte,
            ..Default::default()
        };
        CaretSelection {
            anchor: at(range.start),
            focus: at(range.end),
        }
    }
}

#[derive(Clone)]
pub(crate) struct Field {
    control: Control,
    pub kind: FieldKind,
    known: Rc<RefCell<Known>>,
}

#[derive(Default)]
struct Known {
    held: Held,
    /// What the page's markup says that it holds.
    said: Option<String>,
    /// What it held before the composition that goes on in it.
    composing: Option<Held>,
    look: [Option<String>; LOOK.len()],
    scroll: (i32, i32),
}

impl Field {
    pub(super) fn new(document: &Document, kind: FieldKind) -> Result<Self, JsValue> {
        let control = match kind {
            FieldKind::Lines => {
                Control::Lines(document.create_element("textarea")?.unchecked_into())
            },
            FieldKind::Line | FieldKind::Password => {
                let input: HtmlInputElement = document.create_element("input")?.unchecked_into();
                input.set_type(match kind {
                    FieldKind::Password => "password",
                    _ => "text",
                });
                Control::Line(input)
            },
        };
        Ok(Self {
            control,
            kind,
            known: Rc::default(),
        })
    }

    pub fn element(&self) -> &HtmlElement {
        match &self.control {
            Control::Line(input) => input,
            Control::Lines(area) => area,
        }
    }

    /// What it held when last looked at.
    pub fn held(&self) -> Held {
        self.known.borrow().held.clone()
    }

    pub fn hold(&self, held: Held) {
        self.known.borrow_mut().held = held;
    }

    pub fn selected(&self) -> Option<Selected> {
        let (start, end, direction) = match &self.control {
            Control::Line(field) => (
                field.selection_start(),
                field.selection_end(),
                field.selection_direction(),
            ),
            Control::Lines(field) => (
                field.selection_start(),
                field.selection_end(),
                field.selection_direction(),
            ),
        };
        let (start, end) = (start.ok()??, end.ok()??);
        Some(Selected {
            start,
            end,
            backward: start < end && direction.ok().flatten().as_deref() == Some("backward"),
        })
    }

    /// Looks at what the browser made of it.
    pub fn read(&self) -> Held {
        let held = Held {
            text: match &self.control {
                Control::Line(field) => field.value(),
                Control::Lines(field) => field.value(),
            },
            selected: self.selected(),
        };
        self.known.borrow_mut().held = held.clone();
        held
    }

    pub fn begin_composition(&self) {
        let mut known = self.known.borrow_mut();
        known.composing = Some(known.held.clone());
    }

    pub fn composing(&self) -> Option<Held> {
        self.known.borrow().composing.clone()
    }

    pub fn end_composition(&self) -> Option<Held> {
        let _ = self.element().style().remove_property("transform");
        self.known.borrow_mut().composing.take()
    }

    /// Leaves the field alone while the browser composes in it, which any change would end.
    pub fn write(&self, text: &str) {
        let mut known = self.known.borrow_mut();
        if known.composing.is_some() {
            return;
        }
        if known.held.text != text {
            known.held = Held {
                text: text.to_owned(),
                selected: None,
            };
            match &self.control {
                Control::Line(field) => field.set_value(text),
                Control::Lines(field) => field.set_value(text),
            }
        }
        if known.said.as_deref() != Some(text) {
            known.said = Some(text.to_owned());
            match &self.control {
                Control::Line(field) => field.set_default_value(text),
                Control::Lines(field) => drop(field.set_default_value(text)),
            }
        }
    }

    pub(super) fn write_app_text(&self, text: &str) {
        self.write(&held_text(text, self.kind));
    }

    fn select(&self, selected: Selected) -> bool {
        let mut known = self.known.borrow_mut();
        if known.composing.is_some() || known.held.selected == Some(selected) {
            return false;
        }
        known.held.selected = Some(selected);
        let Selected {
            start,
            end,
            backward,
        } = selected;
        let way = if backward { "backward" } else { "forward" };
        let _ = match &self.control {
            Control::Line(field) => field.set_selection_range_with_direction(start, end, way),
            Control::Lines(field) => field.set_selection_range_with_direction(start, end, way),
        };
        true
    }

    pub(super) fn place(&self, rect: Option<[f32; 4]>) -> Result<(), JsValue> {
        let style = self.element().style();
        let sides = ["left", "top", "width", "height"];
        for (side, value) in sides.into_iter().zip(rect.unwrap_or_default()) {
            style.set_property(side, &format!("{value}px"))?;
        }
        Ok(())
    }

    fn look_like(&self, painted: impl Fn(&str) -> Option<String>, zoom: f32) {
        let mut known = self.known.borrow_mut();
        let style = self.element().style();
        for (property, shown) in LOOK.into_iter().zip(&mut known.look) {
            let mut value = painted(property);
            if let Some(length) = value.as_deref().and_then(|value| value.strip_suffix("px"))
                && let Ok(length) = length.parse::<f32>()
            {
                value = Some(format!("{}px", length * zoom));
            }
            if value != *shown {
                // An empty value takes the property away.
                let _ = style.set_property(property, value.as_deref().unwrap_or(""));
                *shown = value;
            }
        }
    }

    fn scroll_to(&self, scroll: (i32, i32), moved: bool) {
        let mut known = self.known.borrow_mut();
        if moved || known.scroll != scroll {
            known.scroll = scroll;
            self.element().set_scroll_left(scroll.0);
            self.element().set_scroll_top(scroll.1);
        }
    }
}

impl MirrorHandle {
    /// The browser's field that an event is about.
    pub fn field_of(&self, target: Option<EventTarget>) -> Option<(u64, Field)> {
        let element = target?.dyn_into::<Element>().ok()?;
        let shared = self.shared.borrow();
        let id = shared.id_of(&element)?;
        Some((id, shared.fields.get(&id)?.clone()))
    }

    /// Has the browser's field say what the app's focused field says.
    pub fn show<State, Logic, V>(&self, host: &Host<State, Logic, V>)
    where
        State: 'static,
        Logic: FnMut(&State) -> V + 'static,
        V: RootView<State>,
    {
        let Some(focused) = host.focused_field() else {
            return;
        };
        let field = self.shared.borrow().fields.get(&focused.node).cloned();
        let Some(field) = field.filter(|field| field.composing().is_none()) else {
            return;
        };
        let text = held_text(&focused.text, field.kind);
        field.write(&text);
        let at = |place: CaretPosition| units_at(&text, from_app(&focused.text, place.byte));
        let (anchor, caret) = (at(focused.selection.anchor), at(focused.selection.focus));
        let moved = field.select(Selected {
            start: anchor.min(caret),
            end: anchor.max(caret),
            backward: caret < anchor,
        });
        let (Some(layout), Some(runner)) = (&host.s.layout, &host.s.runner) else {
            return;
        };
        let Some(node) = (host.hooks.focused_text)(runner).map(|slot| slot.node) else {
            return;
        };
        let zoom = host.ui_zoom();
        field.look_like(|property| layout.computed_value(node, property), zoom);
        let (x, y) = layout
            .element_scroll()
            .get(&node)
            .copied()
            .unwrap_or_default();
        field.scroll_to(((x * zoom) as i32, (y * zoom) as i32), moved);
    }

    /// Puts the browser's caret where the app paints its own, for the length of a composition.
    /// The input method opens its window there.
    pub fn align(&self, field: &Field, caret: (f32, f32, f32, f32)) -> Result<(), JsValue> {
        let element = field.element();
        let document = element.owner_document().ok_or(JsValue::NULL)?;
        let held = field.held();
        let (before, after) = held.text.split_at(held.caret());
        let after = after.split('\n').next().unwrap_or("");
        let stand_in: HtmlElement = document.create_element("div")?.unchecked_into();
        let mark: HtmlElement = document.create_element("span")?.unchecked_into();
        stand_in.style().set_css_text(&element.style().css_text());
        let wrapping = if field.kind == FieldKind::Lines {
            "break-word"
        } else {
            "normal"
        };
        for (property, value) in [
            ("visibility", "hidden"),
            ("height", "auto"),
            ("white-space-collapse", "preserve"),
            ("overflow-wrap", wrapping),
        ] {
            stand_in.style().set_property(property, value)?;
        }
        if field.kind != FieldKind::Lines {
            stand_in.style().set_property("text-wrap-mode", "nowrap")?;
        }
        let text = |text: &str| document.create_text_node(text);
        stand_in.append_child(&text(before))?;
        mark.append_child(&text("\u{200b}"))?;
        stand_in.append_child(&mark)?;
        stand_in.append_child(&text(after))?;
        element
            .parent_node()
            .ok_or(JsValue::NULL)?
            .append_child(&stand_in)?;
        let (at, from) = (
            mark.get_bounding_client_rect(),
            stand_in.get_bounding_client_rect(),
        );
        stand_in.remove();
        let page = self.root.get_bounding_client_rect();
        let here = element.get_bounding_client_rect();
        // One line stands in the middle of a field that is higher.
        let middle = if field.kind == FieldKind::Lines {
            0.0
        } else {
            (here.height() - from.height()) / 2.0
        };
        let x = at.left() - from.left() - f64::from(element.scroll_left());
        let y = at.top() - from.top() - f64::from(element.scroll_top()) + middle;
        let shift_x = page.left() + f64::from(caret.0) - here.left() - x;
        let shift_y = page.top() + f64::from(caret.1) - here.top() - y;
        element
            .style()
            .set_property("transform", &format!("translate({shift_x}px,{shift_y}px)"))
    }

    /// A touch keyboard opens for a field that gets the focus while the touch is handled.
    pub fn call_keyboard(&self) {
        let field = {
            let shared = self.shared.borrow();
            let focused = shared
                .focused
                .as_deref()
                .map(|element| shared.id_of(element));
            focused
                .flatten()
                .is_some_and(|id| shared.fields.contains_key(&id))
        };
        if field {
            self.take_focus();
        }
    }
}
