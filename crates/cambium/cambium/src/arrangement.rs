use meristem::ViewSequence;
use sprigging::Placement;

use crate::pod::GenetElement;
use crate::{El, GenetCtx, el};

pub fn placed<State, Action, Seq>(placement: Placement, child: Seq) -> El<Seq, State, Action>
where
    State: 'static,
    Action: 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    el("div", child)
        .attr("class", "arranged")
        .attr("style", placement.style())
}

pub fn placed_with<State, Action, Seq>(
    placement: Placement,
    extra_css: impl AsRef<str>,
    child: Seq,
) -> El<Seq, State, Action>
where
    State: 'static,
    Action: 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    el("div", child).attr("class", "arranged").attr(
        "style",
        format!("{} {}", placement.style(), extra_css.as_ref()),
    )
}

pub fn arrangement<State, Action, Seq>(
    width: f32,
    height: f32,
    children: Seq,
) -> El<Seq, State, Action>
where
    State: 'static,
    Action: 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    el("div", children).attr("class", "arrangement").attr(
        "style",
        format!("position: relative; width: {width}px; height: {height}px;"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GenetAppRunner;
    use genet_scripted_dom::ScriptedDom;
    use layout_dom_api::{LayoutDom, LocalName, Namespace};
    use sprigging::VirtualWindow;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn style_of(dom: &ScriptedDom, node: genet_scripted_dom::NodeId) -> String {
        dom.attribute(node, &Namespace::from(""), &LocalName::from("style"))
            .unwrap_or_default()
            .to_string()
    }

    struct ListState {
        scroll: f32,
    }

    fn list_view(state: &ListState) -> El<Vec<El<String, ListState, ()>>, ListState, ()> {
        let vw = VirtualWindow {
            total_rows: 10_000,
            row_height: 24.0,
            viewport_height: 300.0,
            scroll: state.scroll,
            overscan: 3,
        };
        let rows: Vec<El<String, ListState, ()>> = vw
            .range()
            .map(|i| placed(vw.row_placement(i), format!("row {i}")))
            .collect();
        arrangement(300.0, vw.total_height(), rows)
    }

    #[test]
    fn ten_thousand_rows_materialize_only_the_window() {
        let dom = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner =
            GenetAppRunner::<_, _, _, ()>::new(dom.clone(), list_view, ListState { scroll: 0.0 });
        let root = runner.root();
        {
            let d = dom.borrow();
            let count = d.dom_children(root).count();
            assert!(
                count < 30,
                "10k rows materialize as a sliver, got {count} children"
            );
            assert!(
                style_of(&d, root).contains("height: 240000px"),
                "the container claims the full extent",
            );
        }

        runner.update(|s| s.scroll = 4800.0);
        let d = dom.borrow();
        let children: Vec<_> = d.dom_children(root).collect();
        assert!(
            children.len() < 30,
            "the window stays a sliver after scroll"
        );
        let first_style = style_of(&d, children[0]);
        assert!(
            first_style.contains("top: 4728px"),
            "the first materialized row sits at the scrolled window (197 * 24), got {first_style}",
        );
    }

    struct Cards {
        a: Placement,
        b: Placement,
    }

    fn cards_view(
        state: &Cards,
    ) -> El<(El<&'static str, Cards, ()>, El<&'static str, Cards, ()>), Cards, ()> {
        arrangement(
            400.0,
            300.0,
            (placed(state.a, "card a"), placed(state.b, "card b")),
        )
    }

    #[test]
    fn dragging_a_card_moves_and_raises_the_same_retained_node() {
        let dom = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::<_, _, _, ()>::new(
            dom.clone(),
            cards_view,
            Cards {
                a: Placement::new(10.0, 10.0).with_z(1),
                b: Placement::new(60.0, 40.0).with_z(2),
            },
        );
        let root = runner.root();
        let before: Vec<_> = dom.borrow().dom_children(root).collect();
        assert_eq!(before.len(), 2);

        runner.update(|s| s.a = Placement::new(200.0, 120.0).with_z(3));

        let d = dom.borrow();
        let after: Vec<_> = d.dom_children(root).collect();
        assert_eq!(
            before, after,
            "re-placement retains the same child nodes (attribute diff, not rebuild)",
        );
        let a_style = style_of(&d, after[0]);
        assert!(
            a_style.contains("inset-inline-start: 200px")
                && a_style.contains("top: 120px")
                && a_style.contains("z-index: 3"),
            "card a moved and raised: {a_style}",
        );
        assert!(
            style_of(&d, after[1]).contains("z-index: 2"),
            "card b keeps its stacking",
        );
    }
}
