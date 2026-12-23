use crate::pod::GenetElement;
use crate::{
    GenetCtx, Key, NamedKey, PointerEvent, PointerPhase, ValueEvent, View, el, on_key, on_pointer,
    on_value,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Slider {
    pub value: f32,
    pub step: f32,
    pub page_step: f32,
    pub label: String,
}

impl Slider {
    pub fn new(value: f32) -> Self {
        Self {
            value: value.clamp(0.0, 1.0),
            step: 0.01,
            page_step: 0.1,
            label: "Value".into(),
        }
    }

    pub fn with_steps(mut self, step: f32, page_step: f32) -> Self {
        self.step = step.clamp(0.0, 1.0);
        self.page_step = page_step.clamp(0.0, 1.0);
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
}

impl Default for Slider {
    fn default() -> Self {
        Self::new(0.0)
    }
}

pub fn slider(state: &Slider) -> impl View<Slider, (), GenetCtx, Element = GenetElement> + use<> {
    let pct = state.value.clamp(0.0, 1.0) * 100.0;
    let thumb = el::<_, Slider, ()>("div", ())
        .attr("class", "slider-thumb")
        .attr("style", format!("position: absolute; left: {pct}%;"));
    let pointer = on_pointer(
        el::<_, Slider, ()>("div", thumb)
            .attr("class", "slider-track")
            .attr("role", "slider")
            .attr("aria-label", state.label.clone())
            .attr("aria-valuemin", "0")
            .attr("aria-valuemax", "1")
            .attr("aria-valuenow", state.value.clamp(0.0, 1.0).to_string())
            .attr("aria-valuetext", format!("{pct:.0}%"))
            .attr("data-cambium-set-value", "true")
            .attr("data-cambium-step", state.step.to_string())
            .attr("data-cambium-page-step", state.page_step.to_string())
            .attr("tabindex", "0")
            .attr("style", "position: relative;"),
        |s: &mut Slider, e: PointerEvent| {
            if e.phase != PointerPhase::Cancel && e.size.0 > 0.0 {
                s.value = (e.local.0 / e.size.0).clamp(0.0, 1.0);
            }
        },
    );
    let keyed = on_key(pointer, |s: &mut Slider, event| {
        let handled = match &event.key {
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowDown) => {
                s.value = (s.value - s.step).clamp(0.0, 1.0);
                true
            },
            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowUp) => {
                s.value = (s.value + s.step).clamp(0.0, 1.0);
                true
            },
            Key::Named(NamedKey::PageDown) => {
                s.value = (s.value - s.page_step).clamp(0.0, 1.0);
                true
            },
            Key::Named(NamedKey::PageUp) => {
                s.value = (s.value + s.page_step).clamp(0.0, 1.0);
                true
            },
            Key::Named(NamedKey::Home) => {
                s.value = 0.0;
                true
            },
            Key::Named(NamedKey::End) => {
                s.value = 1.0;
                true
            },
            _ => false,
        };
        if handled {
            event.prevent_default();
        }
    });
    on_value(keyed, |s: &mut Slider, event: ValueEvent| {
        if event.value.is_finite() {
            s.value = event.value.clamp(0.0, 1.0) as f32;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_clamps() {
        assert_eq!(Slider::new(0.5).value, 0.5);
        assert_eq!(Slider::new(-1.0).value, 0.0);
        assert_eq!(Slider::new(2.0).value, 1.0);
    }

    #[test]
    fn accessibility_values_route_to_the_slider_and_respect_its_range() {
        use std::{cell::RefCell, rc::Rc};

        use crate::{AnyView, DomHandle, GenetAppRunner};
        use genet_scripted_dom::ScriptedDom;

        type SliderView = Box<dyn AnyView<Slider, (), GenetCtx, GenetElement>>;
        fn view(state: &Slider) -> SliderView {
            Box::new(slider(state))
        }
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::<_, _, _, ()>::new(dom, view, Slider::new(0.5));
        let root = runner.root();
        for (requested, expected) in [(0.37, 0.37), (-1.0, 0.0), (2.0, 1.0)] {
            runner.dispatch_value(root, ValueEvent { value: requested });
            assert_eq!(runner.state().value, expected);
        }
        for refused in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            runner.dispatch_value(root, ValueEvent { value: refused });
            assert_eq!(runner.state().value, 1.0);
        }
    }

    #[test]
    fn pointer_cancel_keeps_last_drag_value() {
        use std::{cell::RefCell, rc::Rc};

        use crate::{AnyView, DomHandle, GenetAppRunner, PointerEvent, PointerPhase};
        use genet_scripted_dom::ScriptedDom;

        type SliderView = Box<dyn AnyView<Slider, (), GenetCtx, GenetElement>>;
        fn view(state: &Slider) -> SliderView {
            Box::new(slider(state))
        }
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::<_, _, _, ()>::new(dom, view, Slider::new(0.5));
        let track = runner.root();

        runner.dispatch_pointer_down(
            track,
            PointerEvent::new(PointerPhase::Down, (30.0, 0.0), (100.0, 10.0)),
        );
        assert!((runner.state().value - 0.3).abs() < f32::EPSILON);
        runner.dispatch_pointer_up(PointerEvent::new(
            PointerPhase::Cancel,
            (90.0, 0.0),
            (100.0, 10.0),
        ));
        assert!((runner.state().value - 0.3).abs() < f32::EPSILON);
    }
}
