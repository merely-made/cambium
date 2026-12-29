use genet_scripted_dom::ScriptedDom;

use super::super::tests::{VIEWPORT, div};
use super::super::*;
use crate::WindowDom;

const FIXED: &str = "position:fixed;left:10px;top:20px;width:50px;height:30px;";

fn laid_out(dom: &ScriptedDom) -> OwnedLayout {
    let (width, height) = VIEWPORT;
    OwnedLayout::new(dom, &[""], width, height, &[], &Default::default())
}

/// A page that is taller than its window, with one box in it.
fn page(declarations: &str) -> (ScriptedDom, NodeId, NodeId) {
    let mut dom = ScriptedDom::new();
    let document = dom.document();
    let page = div(&mut dom, document, "height:2000px;");
    let node = div(&mut dom, page, declarations);
    (dom, page, node)
}

#[test]
fn what_has_a_fixed_position_stays_where_it_is_in_the_window() {
    let (mut dom, _, fixed) = page(FIXED);
    let inside = div(&mut dom, fixed, "margin:5px;width:10px;height:10px;");
    let mut layout = laid_out(&dom);
    let places = [
        (fixed, (10.0, 20.0, 50.0, 30.0)),
        (inside, (15.0, 25.0, 10.0, 10.0)),
    ];
    for scroll in [0.0, 300.0, 700.0] {
        layout.set_viewport_scroll((0.0, scroll));
        assert_eq!(layout.viewport_scroll(), (0.0, scroll));
        for (node, place) in places {
            assert_eq!(layout.visible_rect(&dom, node), Some(place));
            let mut walked_rect = None;
            layout.walk_painted_geometry(&dom, |walked, geometry| {
                if walked == node {
                    walked_rect = geometry.border_rect;
                }
            });
            assert_eq!(walked_rect, Some(place));
            assert_eq!(layout.scroll_into_view(&dom, node, ScrollAlign::Start), []);
        }
        assert_eq!(layout.hit_test(&dom, 12.0, 22.0), Some(fixed));
        assert_eq!(layout.hit_test(&dom, 20.0, 30.0), Some(inside));
        // The page still scrolls with the pointer over it.
        let turned = layout.scroll_at_target(&dom, (12.0, 22.0), (0.0, 40.0), |_| true);
        assert_eq!(turned, Some(ScrollTarget::Document));
    }
}

#[test]
fn revealing_a_child_scrolls_the_fixed_panel_but_leaves_the_page_alone() {
    let (mut dom, _, panel) = page(&format!("{FIXED}overflow:auto;"));
    div(&mut dom, panel, "height:150px;");
    let target = div(&mut dom, panel, "height:20px;");
    let mut layout = laid_out(&dom);
    layout.set_viewport_scroll((0.0, 550.0));
    assert_eq!(layout.visible_rect(&dom, target), None);
    assert_eq!(
        layout.scroll_into_view(&dom, target, ScrollAlign::Nearest),
        [ScrollTarget::Element(panel)]
    );
    assert_eq!(layout.viewport_scroll(), (0.0, 550.0));
    assert_eq!(layout.element_scroll()[&panel], (0.0, 140.0));
    assert_eq!(layout.hit_test(&dom, 20.0, 40.0), Some(target));
    layout.set_viewport_scroll((0.0, 750.0));
    assert_eq!(layout.hit_test(&dom, 20.0, 40.0), Some(target));
    assert_eq!(
        layout.visible_rect(&dom, target),
        Some((10.0, 30.0, 50.0, 20.0))
    );
}

#[test]
fn a_box_moves_with_what_holds_it() {
    let (mut dom, page, around) = page("position:relative;width:200px;height:100px;");
    let scroller = div(&mut dom, around, "width:200px;height:50px;overflow:auto;");
    let flows = div(&mut dom, scroller, "height:500px;");
    let placed = div(
        &mut dom,
        scroller,
        "position:absolute;left:0;top:60px;width:50px;height:20px;",
    );
    let mut layout = laid_out(&dom);
    let holders = |layout: &OwnedLayout, node| layout.holders(node).collect::<Vec<_>>();
    assert_eq!(holders(&layout, flows), [scroller, around, page]);
    assert_eq!(holders(&layout, placed), [around, page]);

    let place = Some((0.0, 60.0, 50.0, 20.0));
    assert_eq!(layout.visible_rect(&dom, placed), place);
    let turned = layout.scroll_at_target(&dom, (10.0, 10.0), (0.0, 30.0), |_| true);
    assert_eq!(turned, Some(ScrollTarget::Element(scroller)));
    assert_eq!(layout.visible_rect(&dom, placed), place);
    let turned = layout.scroll_at_target(&dom, (10.0, 70.0), (0.0, 30.0), |_| true);
    assert_eq!(turned, Some(ScrollTarget::Document));
    assert_eq!(layout.element_scroll()[&scroller], (0.0, 30.0));
}

#[test]
fn no_scrolling_shows_the_rest_of_a_fixed_box() {
    let tall = VIEWPORT.1 + 100.0;
    for (position, lost) in [("absolute", 0.0), ("fixed", 100.0)] {
        let declarations = format!("position:{position};left:0;top:0;width:20px;height:{tall}px;");
        let (dom, _, node) = page(&declarations);
        let layout = laid_out(&dom);
        let out = layout.out_of_reach(&dom, node, |_| false);
        assert_eq!(out, Some([0.0, lost]), "{position}");
    }
}

/// What is on screen keeps its own places until the next picture is shown.
#[test]
fn scrolling_past_a_fixed_box_copies_no_layout() {
    for declarations in [FIXED, "height:50px;"] {
        let (dom, ..) = page(declarations);
        let view = WindowDom::document(&dom);
        let mut layout = laid_out(&dom);
        let mut shown = layout.presented_input(&view);
        assert_eq!(layout.take_input_full_plane_copies(), 1);
        for step in 1..6 {
            let was = shown.hit_at(12.0, 22.0);
            layout.set_viewport_scroll((0.0, 100.0 * step as f32));
            assert_eq!(shown.hit_at(12.0, 22.0), was);
            let next = layout.presented_input(&view);
            layout.recycle_input_planes(&view, std::mem::replace(&mut shown, next));
        }
        assert_eq!(layout.take_input_full_plane_copies(), 0, "{declarations}");
    }
}

#[test]
fn the_left_end_of_an_rtl_panel_is_reachable_by_wheel_thumb_and_reveal() {
    let (mut dom, _, panel) = page(
        "position:fixed;left:10px;top:20px;width:100px;height:80px;overflow:auto;direction:rtl;",
    );
    let row = div(&mut dom, panel, "width:300px;height:50px;");
    let end = div(&mut dom, row, "width:20px;height:30px;margin-right:280px;");
    let mut layout = laid_out(&dom);
    let target = ScrollTarget::Element(panel);
    let bar = |layout: &OwnedLayout| {
        layout
            .scrollbars(&dom)
            .into_iter()
            .find(|bar| bar.target == target && bar.axis == ScrollAxis::Horizontal)
            .unwrap()
    };
    assert_eq!(layout.visible_rect(&dom, end), None);
    assert_eq!(bar(&layout).range, 200.0);
    assert_eq!(bar(&layout).offset, 200.0);
    assert_eq!(
        layout.lost_of(&dom, end, layout.painted_rect(&dom, end).unwrap(), |_| {
            false
        }),
        [0.0; 2]
    );
    assert_eq!(
        layout.scroll_at_target(&dom, (50.0, 45.0), (-350.0, 0.0), |_| true),
        Some(target)
    );
    assert_eq!(layout.element_scroll()[&panel], (-200.0, 0.0));
    assert_eq!(bar(&layout).offset, 0.0);
    assert_eq!(layout.hit_test(&dom, 15.0, 25.0), Some(end));
    layout.clamp_element_scroll(&dom);
    assert_eq!(layout.element_scroll()[&panel].0, -200.0);
    assert!(layout.set_scroll_offset(&dom, target, ScrollAxis::Horizontal, 200.0));
    assert_eq!(layout.element_scroll()[&panel].0, 0.0);
    assert_eq!(
        layout.scroll_into_view(&dom, end, ScrollAlign::Nearest),
        [target]
    );
    assert_eq!(layout.element_scroll()[&panel].0, -200.0);
    assert_eq!(
        layout.visible_rect(&dom, end),
        Some((10.0, 20.0, 20.0, 30.0))
    );
}
