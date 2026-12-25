use cambium::{
    AnyView, GenetCtx, GenetElement, POPOVER_CSS, Popover, PopoverPlacement, PopoverState, button,
    el, popover,
};
use cambium_genet_winit_host::{Harness, Init, inert_hooks};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};

#[derive(Clone, Copy)]
struct Case {
    placement: PopoverPlacement,
    toolbar: &'static str,
    open: bool,
}

type Child = Box<dyn AnyView<Case, (), GenetCtx, GenetElement>>;
type Logic = fn(&Case) -> Child;
type Rect = (f32, f32, f32, f32);

fn root(case: &Case) -> Child {
    let state = PopoverState {
        open: case.open,
        return_focus: false,
    };
    let pop = popover(
        Popover::new("Open", &state)
            .with_placement(case.placement)
            .with_trigger_attr("id", "trigger"),
        |_: &mut Case, _| {},
        || Some(Box::new(el("div", "Panel").attr("style", "width:160px; height:40px;")) as Child),
    );
    Box::new(el(
        "div",
        (
            el("div", ()).attr("style", "height:120px;"),
            el(
                "div",
                (
                    button("Before", |_: &mut Case, _| {}),
                    pop,
                    button("After", |_: &mut Case, _| {}).attr("id", "after"),
                ),
            )
            .attr("style", case.toolbar),
        ),
    ))
}

fn find(dom: &ScriptedDom, node: NodeId, name: &str, value: &str) -> Option<NodeId> {
    if dom.attribute(node, &Namespace::from(""), &LocalName::from(name)) == Some(value) {
        return Some(node);
    }
    dom.dom_children(node)
        .find_map(|child| find(dom, child, name, value))
}

fn host(case: Case, sheet: &str) -> Harness<Case, Logic, Child> {
    let mut host = Harness::with_hooks(
        Init {
            state: case,
            logic: root as Logic,
            sheet: format!("{POPOVER_CSS}{sheet}"),
            fonts: Vec::new(),
            images: Vec::new(),
        },
        inert_hooks(),
    );
    host.layout_at(800.0, 400.0);
    host
}

fn rect_in(host: &Harness<Case, Logic, Child>, name: &str, value: &str) -> Rect {
    let node = host.with_dom(|dom| find(dom, dom.document(), name, value).expect(value));
    host.painted_rect(node).expect("layout")
}

fn rect_of(case: Case, name: &str, value: &str) -> Rect {
    rect_in(&host(case, ""), name, value)
}

fn rects(case: Case) -> (Rect, Rect) {
    (
        rect_of(case, "id", "trigger"),
        rect_of(case, "class", "popover"),
    )
}

#[track_caller]
fn near(actual: f32, expected: f32, what: &str) {
    assert!(
        (actual - expected).abs() <= 1.0,
        "{what}: expected {expected}, got {actual}",
    );
}

const TOOLBARS: [&str; 2] = ["display:flex; gap:8px;", "display:block;"];

#[test]
fn a_below_start_panel_opens_under_its_trigger() {
    for toolbar in TOOLBARS {
        let ((x, y, _, height), (panel_x, panel_y, _, _)) = rects(Case {
            placement: PopoverPlacement::BelowStart,
            toolbar,
            open: true,
        });
        near(
            panel_y,
            y + height,
            &format!("the panel's top in `{toolbar}`"),
        );
        near(panel_x, x, &format!("the panel's start in `{toolbar}`"));
    }
}

#[test]
fn an_above_panel_opens_over_its_trigger() {
    for toolbar in TOOLBARS {
        let ((_, y, _, _), (_, panel_y, _, panel_height)) = rects(Case {
            placement: PopoverPlacement::AboveStart,
            toolbar,
            open: true,
        });
        near(
            panel_y + panel_height,
            y,
            &format!("the panel's bottom in `{toolbar}`"),
        );
    }
}

#[test]
fn an_open_popover_moves_nothing_in_its_toolbar() {
    let after = |open| {
        rect_of(
            Case {
                placement: PopoverPlacement::BelowStart,
                toolbar: "display:flex; flex-wrap:wrap; gap:8px; width:300px;",
                open,
            },
            "id",
            "after",
        )
    };
    assert_eq!(after(true), after(false), "the button after the popover");
}

#[test]
fn a_panel_stays_between_the_sides_of_the_window() {
    let at_the_right = Case {
        placement: PopoverPlacement::BelowStart,
        toolbar: "display:flex; padding-left:600px;",
        open: true,
    };
    let at_the_left = Case {
        placement: PopoverPlacement::BelowEnd,
        toolbar: "display:flex;",
        open: true,
    };
    let margins = ".popover { margin-left:6px; margin-right:6px; }";
    for (case, inside, sheet) in [
        (at_the_right, 640.0, ""),
        (at_the_right, 640.0, margins),
        (at_the_left, 0.0, ""),
        (at_the_left, 0.0, margins),
    ] {
        let mut host = host(case, sheet);
        let what = format!("{:?} with `{sheet}`", case.placement);
        near(rect_in(&host, "class", "popover").0, inside, &what);
        assert_eq!(host.viewport_scroll(), (0.0, 0.0));

        // With room enough it is where its styles put it.
        let trigger = rect_in(&host, "id", "trigger");
        host.layout_at(1600.0, 400.0);
        if case.toolbar == at_the_right.toolbar {
            let margin = if sheet.is_empty() { 0.0 } else { 6.0 };
            near(rect_in(&host, "class", "popover").0, trigger.0 + margin, &what);
        }
        host.layout_at(100.0, 400.0);
        near(rect_in(&host, "class", "popover").0, 0.0, &what);
    }
}

#[test]
fn a_panel_opens_inside_a_window_that_is_scrolled_and_stays_put() {
    let mut host = host(
        Case {
            placement: PopoverPlacement::BelowStart,
            toolbar: "display:flex; width:1200px; padding-left:800px;",
            open: false,
        },
        "",
    );
    host.wheel_at(10.0, 10.0, 200.0, 0.0);
    let scrolled = host.viewport_scroll();
    assert!(scrolled.0 > 100.0);

    host.update(|case| case.open = true);
    let moved = |host: &Harness<Case, Logic, Child>| {
        rect_in(host, "class", "popover").0 - rect_in(host, "id", "trigger").0
    };
    near(rect_in(&host, "class", "popover").0, 640.0, "the panel");
    let by = moved(&host);
    host.update(|case| case.toolbar = "display:flex; width:1300px; padding-left:800px;");
    near(moved(&host), by, "the panel beside its trigger");
    assert_eq!(host.viewport_scroll(), scrolled);
}
