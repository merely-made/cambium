use crate::{
    El, Focusable, GenetCtx, GenetElement, OnClick, OptionalAction, PointerClick, clickable, el,
};
use meristem::ViewSequence;

pub fn button<State, Action, OA, F>(
    label: impl Into<String>,
    handler: F,
) -> Focusable<OnClick<El<String, State, Action>, State, Action, F>>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
    clickable(el::<_, State, Action>("button", label.into()), handler)
}

pub fn button_with<Seq, State, Action, OA, F>(
    child: Seq,
    handler: F,
) -> Focusable<OnClick<El<Seq, State, Action>, State, Action, F>>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    clickable(el::<_, State, Action>("button", child), handler)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::custom_leaf;
    use crate::{AnyView, DomHandle, GenetAppRunner};
    use genet_scripted_dom::{NodeId, ScriptedDom};
    use layout_dom_api::{LayoutDom, LocalName, Namespace};
    use std::cell::RefCell;
    use std::rc::Rc;

    const GLYPH_KEY: u64 = 7;

    type BtnView = Box<dyn AnyView<u32, (), GenetCtx, GenetElement>>;

    fn glyph_button(_presses: &u32) -> BtnView {
        Box::new(button_with(
            custom_leaf::<u32, ()>(GLYPH_KEY, 20, 20),
            |presses: &mut u32, _click: PointerClick| {
                *presses += 1;
            },
        ))
    }

    fn child_named(dom: &ScriptedDom, node: NodeId, name: &str) -> Option<NodeId> {
        dom.dom_children(node).into_iter().find(|&c| {
            dom.element_name(c)
                .is_some_and(|q| AsRef::<str>::as_ref(&q.local) == name)
        })
    }

    #[test]
    fn graph_glyph_leaf_draws_inside_a_native_button_and_the_button_owns_the_click() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::<_, _, _, ()>::new(dom.clone(), glyph_button, 0u32);
        let root = runner.root();

        {
            let d = dom.borrow();
            assert_eq!(
                d.element_name(root).map(|q| q.local.to_string()).as_deref(),
                Some("button"),
                "button_with yields a native <button> root",
            );
            let leaf = child_named(&d, root, "custom-leaf")
                .expect("the glyph leaf is a child of the button");
            assert_eq!(
                d.attribute(leaf, &Namespace::from(""), &LocalName::from("key"))
                    .map(|k| k.to_string())
                    .as_deref(),
                Some("7"),
                "the leaf carries its registry key, which is all layout stamps onto the box",
            );
        }

        runner.dispatch_click(root, PointerClick::at((10.0, 10.0)));
        assert_eq!(*runner.state(), 1, "clicking the button runs the handler");
    }
}
