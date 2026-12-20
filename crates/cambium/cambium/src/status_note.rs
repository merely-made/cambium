use crate::{El, el};

pub fn status_note<State: 'static, Action: 'static>(
    class: &str,
    text: impl Into<String>,
) -> El<String, State, Action> {
    let classes = if class.is_empty() {
        "status-note".to_owned()
    } else {
        format!("status-note {class}")
    };
    el::<_, State, Action>("div", text.into())
        .attr("role", "status")
        .attr("class", classes)
}

pub fn status_note_labelled<State: 'static, Action: 'static>(
    class: &str,
    label: impl Into<String>,
    text: impl Into<String>,
) -> El<String, State, Action> {
    status_note(class, text).attr("aria-label", label)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DomHandle, GenetAppRunner};
    use genet_scripted_dom::ScriptedDom;
    use layout_dom_api::LayoutDom;
    use std::{cell::RefCell, rc::Rc};

    #[test]
    fn note_is_a_status_region_with_a_composed_class() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let runner = GenetAppRunner::<_, _, _, ()>::new(
            dom.clone(),
            |_: &()| status_note_labelled("tools-note", "Overlay availability", "Refused"),
            (),
        );
        let root = runner.root();
        let dom = dom.borrow();
        let attr = |name: &str| {
            dom.attribute(root, &"".into(), &name.into())
                .map(str::to_owned)
        };
        assert_eq!(attr("role").as_deref(), Some("status"));
        assert_eq!(attr("class").as_deref(), Some("status-note tools-note"));
        assert_eq!(attr("aria-label").as_deref(), Some("Overlay availability"));
    }
}
