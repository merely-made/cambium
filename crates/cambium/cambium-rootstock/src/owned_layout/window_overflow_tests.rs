use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDomMut;

use super::tests::{VIEWPORT, div, style};
use super::*;

fn outermost(declarations: &str) -> (ScriptedDom, OwnedLayout, NodeId) {
    let mut dom = ScriptedDom::new();
    let document = dom.document();
    let outermost = div(&mut dom, document, declarations);
    div(&mut dom, outermost, "width:900px;height:1000px;");
    dom.drain_mutations(&mut Vec::new());
    let (width, height) = VIEWPORT;
    let layout = OwnedLayout::new(&dom, &[""], width, height, &[], &Default::default());
    (dom, layout, outermost)
}

fn furthest(layout: &mut OwnedLayout) -> (f32, f32) {
    layout.set_viewport_scroll((10_000.0, 10_000.0));
    layout.viewport_scroll()
}

#[test]
fn the_window_scrolls_as_the_outermost_box_says() {
    for (overflow, expected) in [
        ("", (600.0, 600.0)),
        ("overflow:auto;", (600.0, 600.0)),
        ("overflow:scroll;", (600.0, 600.0)),
        ("overflow:hidden;", (0.0, 0.0)),
        ("overflow:clip;", (0.0, 0.0)),
        ("overflow-x:hidden;overflow-y:auto;", (0.0, 600.0)),
    ] {
        for size in [
            "width:100%;height:100vh;",
            "width:100px;height:100px;",
            "height:800px;",
        ] {
            let declarations = format!("{size}{overflow}");
            let (dom, mut layout, _) = outermost(&declarations);
            assert_eq!(furthest(&mut layout), expected, "{declarations}");
            assert!(layout.element_scroll().is_empty());
            layout.set_viewport_scroll((0.0, 0.0));
            assert_eq!(
                layout.scroll_at_target(&dom, (20.0, 20.0), (10_000.0, 10_000.0), |_| true),
                (expected != (0.0, 0.0)).then_some(ScrollTarget::Document),
                "{declarations}"
            );
        }
    }
}

#[test]
fn an_outermost_box_that_changes_keeps_deciding_whether_the_window_scrolls() {
    let size = "width:100%;height:100vh;";
    let (mut dom, mut layout, node) = outermost(&format!("{size}overflow:hidden;"));
    for (declarations, expected) in [
        ("overflow:hidden;color:red;", (0.0, 0.0)),
        ("color:red;", (600.0, 600.0)),
        ("overflow-y:hidden;color:red;", (600.0, 0.0)),
        ("overflow:hidden;", (0.0, 0.0)),
    ] {
        style(&mut dom, node, &format!("{size}{declarations}"));
        layout.rebuild_drained(&mut dom, VIEWPORT.0, VIEWPORT.1);
        assert_eq!(furthest(&mut layout), expected, "{declarations}");
        assert!(!clips_content(&layout.styles, node), "{declarations}");
    }
}

#[test]
fn a_box_scrolls_only_as_far_as_its_content_reaches() {
    for (declarations, expected) in [
        ("height:50px;", (0.0, 0.0)),
        // Over the padding to the edges of the box, and no further.
        ("height:50px;margin:0 -20px;", (0.0, 0.0)),
        ("height:50px;width:230px;", (30.0, 0.0)),
        ("height:150px;", (0.0, 50.0)),
        ("height:100px;margin-bottom:15px;", (0.0, 15.0)),
    ] {
        let mut dom = ScriptedDom::new();
        let document = dom.document();
        let outermost = div(&mut dom, document, "");
        let around = "width:200px;height:100px;padding:0 20px 10px;overflow:auto;";
        let scroller = div(&mut dom, outermost, around);
        div(&mut dom, scroller, declarations);
        let (width, height) = VIEWPORT;
        let layout = OwnedLayout::new(&dom, &[""], width, height, &[], &Default::default());
        assert_eq!(
            element_scroll_range(&dom, &layout.styles, &layout.fragments, scroller),
            expected,
            "{declarations}"
        );
    }
}
