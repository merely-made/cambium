use super::*;
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::{LayoutDomMut, QualName};

fn fixture(sheet: &str) -> (ScriptedDom, OwnedLayout, NodeId, NodeId) {
    let mut dom = ScriptedDom::new();
    let root = dom.document();
    let a = dom.create_element(QualName::new(
        None,
        Namespace::from(""),
        LocalName::from("div"),
    ));
    let b = dom.create_element(QualName::new(
        None,
        Namespace::from(""),
        LocalName::from("div"),
    ));
    dom.append_child(root, a);
    dom.append_child(root, b);
    for node in [a, b] {
        let text = dom.create_text("Retained text with a second line of words.");
        dom.append_child(node, text);
    }
    let layout = OwnedLayout::new(&dom, &[sheet], 300.0, 100.0, &[], &Default::default());
    (dom, layout, a, b)
}

fn on(hovered: Option<NodeId>, focused: Option<NodeId>) -> Interaction {
    Interaction {
        hovered,
        focused,
        ..Default::default()
    }
}

#[test]
fn equal_hover_cascade_retains_geometry_text_generation_and_scroll() {
    let (dom, mut layout, a, b) = fixture(
        "div { width: 220px; height: 180px; line-height: 200px; overflow: auto; \
         color: black !important; } div:hover { color: red; }",
    );
    let initial_range = element_scroll_range(&dom, &layout.styles, &layout.fragments, a);
    assert!(
        initial_range.1 >= 12.0,
        "the fixture must have a real scroll range: {initial_range:?}"
    );
    layout.set_viewport_scroll((0.0, 40.0));
    layout.set_element_scroll(&dom, HashMap::from([(a, (0.0, 12.0))]));
    assert_eq!(layout.element_scroll()[&a], (0.0, 12.0));
    let generation = layout.generation;
    let rect = layout.painted_rect(&dom, a);
    for hovered in [Some(a), Some(b), None, Some(a)] {
        assert!(!layout.set_interaction(&dom, on(hovered, None)));
        assert_eq!(layout.generation, generation);
        assert_eq!(layout.painted_rect(&dom, a), rect);
        assert_eq!(layout.viewport_scroll(), (0.0, 40.0));
        assert_eq!(layout.element_scroll()[&a], (0.0, 12.0));
        assert_eq!(layout.layout_with_text_us, 0);
    }
}

#[test]
fn hover_geometry_changes_apply_and_revert_on_leave() {
    let (dom, mut layout, a, b) = fixture("div { height: 40px; } div:hover { height: 80px; }");
    let generation = layout.generation;
    let original_b = layout.painted_rect(&dom, b).unwrap();
    assert!(layout.set_interaction(&dom, on(Some(a), None)));
    assert_eq!(layout.generation, generation + 1);
    assert_eq!(layout.painted_rect(&dom, a).unwrap().3, 80.0);
    assert_eq!(layout.painted_rect(&dom, b).unwrap().1, original_b.1 + 40.0);
    assert!(layout.set_interaction(&dom, on(None, None)));
    assert_eq!(layout.painted_rect(&dom, b), Some(original_b));
}

#[test]
fn focus_changes_and_later_dom_rebuilds_keep_the_current_interaction() {
    let (mut dom, mut layout, a, b) = fixture("div { height: 40px; } div:focus { height: 90px; }");
    assert!(!layout.set_interaction(&dom, on(Some(a), None)));
    assert!(layout.set_interaction(&dom, on(Some(a), Some(b))));
    assert_eq!(layout.painted_rect(&dom, b).unwrap().3, 90.0);
    dom.set_attribute(
        a,
        QualName::new(None, Namespace::from(""), LocalName::from("style")),
        "height: 60px",
    );
    layout.rebuild_drained(&mut dom, 400.0, 100.0);
    assert_eq!(layout.painted_rect(&dom, a).unwrap().3, 60.0);
    assert_eq!(layout.painted_rect(&dom, b).unwrap().3, 90.0);
    let generation = layout.generation;
    assert!(!layout.set_interaction(&dom, on(None, Some(b))));
    assert_eq!(layout.generation, generation);
    assert!(layout.set_interaction(&dom, on(None, None)));
    assert_eq!(layout.painted_rect(&dom, b).unwrap().3, 40.0);
}

#[test]
fn changed_color_is_not_mistaken_for_an_equal_cascade() {
    let (dom, mut layout, a, _) = fixture("div { color: black; } div:hover { color: red; }");
    let before = layout.styles.get(a).unwrap().clone();
    assert!(layout.set_interaction(&dom, on(Some(a), None)));
    assert_ne!(layout.styles.get(a).unwrap(), &before);
    assert!(layout.set_interaction(&dom, on(None, None)));
    assert_eq!(layout.styles.get(a).unwrap(), &before);
}

#[test]
fn hover_can_reflow_text_in_a_different_element() {
    let (dom, mut layout, a, b) =
        fixture("div { width: 120px; font-size: 12px; } div:hover + div { font-size: 24px; }");
    let height = layout.painted_rect(&dom, b).unwrap().3;
    assert!(layout.set_interaction(&dom, on(Some(a), None)));
    assert!(layout.painted_rect(&dom, b).unwrap().3 > height);
    assert!(layout.set_interaction(&dom, on(None, None)));
    assert_eq!(layout.painted_rect(&dom, b).unwrap().3, height);
}

#[test]
fn hover_without_dependent_rules_skips_cascade_even_when_focus_has_rules() {
    let (dom, mut layout, a, b) = fixture("div:focus { height: 90px; }");
    let generation = layout.generation;
    for hovered in [Some(a), Some(b), None] {
        assert!(!layout.set_interaction(&dom, on(hovered, None)));
        assert_eq!(layout.stage_timings(), (0, 0, 0));
        assert_eq!(layout.generation, generation);
    }
    assert!(layout.set_interaction(&dom, on(None, Some(a))));
    assert_eq!(layout.painted_rect(&dom, a).unwrap().3, 90.0);
}

#[test]
fn a_focus_that_no_rule_asks_for_styles_nothing_again() {
    let (dom, mut layout, a, b) = fixture("div:focus-visible { height: 90px; }");
    for focused in [Some(a), Some(b), None] {
        assert!(!layout.set_interaction(&dom, on(None, focused)));
        assert_eq!(layout.stage_timings(), (0, 0, 0));
    }
}

#[test]
fn escaped_commented_and_mixed_case_hover_rules_still_apply() {
    for selector in [r"div:\68 over", "div:/**/hover", "div:HoVeR"] {
        let sheet = format!("div {{ height: 40px; }} {selector} {{ height: 80px; }}");
        let (dom, mut layout, a, _) = fixture(&sheet);
        assert!(
            layout.set_interaction(&dom, on(Some(a), None)),
            "{selector}"
        );
        assert_eq!(layout.painted_rect(&dom, a).unwrap().3, 80.0, "{selector}");
    }
}

fn name(local: &str) -> QualName {
    QualName::new(None, Namespace::from(""), LocalName::from(local))
}

fn rows(sheet: &str) -> (ScriptedDom, OwnedLayout, [NodeId; 2], [NodeId; 2]) {
    let mut dom = ScriptedDom::new();
    let list = dom.create_element(name("div"));
    let document = dom.document();
    dom.append_child(document, list);
    let mut rows = [list; 2];
    let mut labels = [list; 2];
    for at in 0..2 {
        rows[at] = dom.create_element(name("div"));
        dom.set_attribute(rows[at], name("class"), "row");
        dom.append_child(list, rows[at]);
        labels[at] = dom.create_element(name("span"));
        dom.append_child(rows[at], labels[at]);
        let text = dom.create_text("A row");
        dom.append_child(labels[at], text);
    }
    let layout = OwnedLayout::new(&dom, &[sheet], 300.0, 100.0, &[], &Default::default());
    (dom, layout, rows, labels)
}

fn height(layout: &OwnedLayout, dom: &ScriptedDom, node: NodeId) -> f32 {
    layout.painted_rect(dom, node).unwrap().3
}

#[test]
fn a_hovered_child_counts_for_the_elements_around_it() {
    let (dom, mut layout, rows, labels) =
        rows(".row { height: 40px; } .row:hover { height: 80px; }");
    assert!(layout.set_interaction(&dom, on(Some(labels[0]), None)));
    assert_eq!(height(&layout, &dom, rows[0]), 80.0);
    assert_eq!(height(&layout, &dom, rows[1]), 40.0);

    assert!(!layout.set_interaction(&dom, on(Some(rows[0]), None)));
    assert_eq!(layout.stage_timings(), (0, 0, 0));

    assert!(layout.set_interaction(&dom, on(Some(labels[1]), None)));
    assert_eq!(height(&layout, &dom, rows[0]), 40.0);
    assert_eq!(height(&layout, &dom, rows[1]), 80.0);
}

#[test]
fn only_what_a_hover_rule_can_reach_is_styled_again() {
    let (dom, mut layout, rows, labels) =
        rows("div { height: 40px; } span:hover { color: red; } .row:focus { height: 90px; }");
    assert!(!layout.set_interaction(&dom, on(Some(rows[0]), None)));
    assert_eq!(layout.stage_timings(), (0, 0, 0));
    assert!(layout.set_interaction(&dom, on(Some(labels[0]), None)));
    assert_eq!(layout.restyled_elements(), 1);

    assert!(!layout.set_interaction(&dom, on(Some(labels[0]), Some(labels[1]))));
    assert!(layout.set_interaction(&dom, on(Some(labels[0]), Some(rows[1]))));
    assert_eq!(height(&layout, &dom, rows[1]), 90.0);
}

#[test]
fn a_class_given_under_a_still_pointer_takes_its_hover_style() {
    let (mut dom, mut layout, rows, labels) =
        rows("div { height: 40px; } .open:hover { height: 80px; }");
    assert!(!layout.set_interaction(&dom, on(Some(labels[0]), None)));
    dom.set_attribute(rows[0], name("class"), "row open");
    layout.rebuild_drained(&mut dom, 300.0, 100.0);
    assert_eq!(height(&layout, &dom, rows[0]), 80.0);
    dom.set_attribute(rows[0], name("class"), "row");
    layout.rebuild_drained(&mut dom, 300.0, 100.0);
    assert_eq!(height(&layout, &dom, rows[0]), 40.0);
}

#[test]
fn a_hovered_element_that_leaves_the_document_is_let_go() {
    let (mut dom, mut layout, rows, labels) =
        rows(".row { height: 40px; } .row:hover { height: 80px; }");
    assert!(layout.set_interaction(&dom, on(Some(labels[0]), None)));
    dom.remove(rows[0]);
    layout.rebuild_drained(&mut dom, 300.0, 100.0);
    assert_eq!(height(&layout, &dom, rows[1]), 40.0);
    assert!(layout.set_interaction(&dom, on(Some(rows[1]), None)));
    assert_eq!(height(&layout, &dom, rows[1]), 80.0);
}

#[test]
fn rules_name_the_elements_they_can_reach() {
    for (selector, every, classes, names) in [
        (
            ".a.b:hover, .c > .d:hover .e",
            false,
            vec!["a", "d"],
            vec![],
        ),
        ("button.a:hover::before", false, vec!["a"], vec![]),
        (
            "button[title=\"x, .y:hover\"]:hover span",
            false,
            vec![],
            vec!["button"],
        ),
        ("#top.a:HOVER", false, vec!["a"], vec![]),
        (".a .b", false, vec![], vec![]),
        ("*:hover", true, vec![], vec![]),
        ("#top:hover", true, vec![], vec![]),
        ("[role=menu]:hover", true, vec![], vec![]),
        (".a:not(:hover)", true, vec![], vec![]),
        (":is(:hover):is(b)", true, vec![], vec![]),
        // Another pseudo-class whose name only begins like it.
        (":hover-visible, a:is(.b:hovers)", false, vec![], vec![]),
    ] {
        let mut reach = Reach::default();
        for compound in compounds(selector) {
            reach.note(&compound, ":hover");
        }
        let expected = Reach {
            every,
            classes: classes.into_iter().map(str::to_owned).collect(),
            names: names.into_iter().map(str::to_owned).collect(),
        };
        assert_eq!(reach, expected, "{selector}");
    }
}
