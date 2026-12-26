use cambium::{
    AnyView, GenetCtx, GenetElement, PointerClick, PointerEvent, PointerPhase, TextInput,
    clickable, el, map_state, on_pointer, text, text_field,
};
use cambium_genet_winit_host::{
    Harness, Key, KeyPress, Modifiers, Motion, NamedKey, Preferences, ScrollAxis, ScrollTarget,
};
use taproot::Selector;

#[derive(Default)]
struct App {
    clicks: usize,
    button_clicks: usize,
    drag_moves: usize,
    drag_active: bool,
    input: TextInput,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;

const CSS: &str = r#"
.page { width: 400px; height: 300px; overflow-y: auto; }
.outer-pad { height: 220px; }
.inner { width: 320px; height: 140px; overflow-y: auto; }
.row { height: 50px; }
.drag-box { height: 60px; touch-action: none; }
.plain { display: block; width: 100px; height: 40px; }
.field { width: 200px; height: 30px; }
"#;

fn view(app: &App) -> Child {
    let inner_rows: Vec<Child> = (0..10)
        .map(|i| {
            Box::new(
                clickable(
                    el("div", text(format!("row-{i}"))).attr("class", "row"),
                    |state: &mut App, _: PointerClick| state.clicks += 1,
                ),
            ) as Child
        })
        .collect();

    let drag_box = on_pointer(
        el("div", text("drag-me")).attr("class", "drag-box"),
        |state: &mut App, event: PointerEvent| match event.phase {
            PointerPhase::Down => state.drag_active = true,
            PointerPhase::Move if state.drag_active => state.drag_moves += 1,
            PointerPhase::Up | PointerPhase::Cancel => state.drag_active = false,
            _ => {},
        },
    );

    let btn = clickable(
        el("button", text("press")).attr("class", "plain"),
        |state: &mut App, _: PointerClick| state.button_clicks += 1,
    );

    Box::new(
        el(
            "div",
            (
                el("div", inner_rows).attr("class", "inner"),
                drag_box,
                btn,
                el(
                    "div",
                    map_state(text_field(&app.input), |state: &mut App| &mut state.input),
                )
                .attr("class", "field"),
                el("div", text("pad-1")).attr("class", "outer-pad"),
                el("div", text("pad-2")).attr("class", "outer-pad"),
            ),
        )
        .attr("class", "page"),
    )
}

fn harness() -> Harness<App, fn(&App) -> Child, Child> {
    harness_with("")
}

fn harness_with(more: &str) -> Harness<App, fn(&App) -> Child, Child> {
    let sheet = format!("{CSS}{more}");
    let mut h = Harness::new(sheet, App::default(), view as fn(&App) -> Child);
    h.layout_at(400.0, 300.0);
    h
}

fn node_by_class(h: &Harness<App, fn(&App) -> Child, Child>, class: &str) -> genet_scripted_dom::NodeId {
    let dom = h.runner().dom();
    let dom = dom.borrow();
    taproot::matching_classes(&dom, &Selector::class(class))[0]
}

fn element_scroll_y(h: &Harness<App, fn(&App) -> Child, Child>, class: &str) -> f32 {
    let id = node_by_class(h, class);
    h.element_scroll(id).1
}

#[test]
fn wheel_at_scrolls_target_without_prior_pointer_move() {
    let mut h = harness();
    assert_eq!(element_scroll_y(&h, "inner"), 0.0);
    h.wheel_at(100.0, 40.0, 0.0, 60.0);
    assert_eq!(element_scroll_y(&h, "inner"), 60.0);
}

#[test]
fn touch_tap_within_slop_clicks_without_scrolling() {
    let mut h = harness();
    h.touch_start(1, 80.0, 30.0, 0.0);
    h.touch_move(1, 82.0, 33.0, 16.0);
    h.touch_end(1, 82.0, 33.0, 32.0);
    assert_eq!(h.state().clicks, 1);
    assert_eq!(element_scroll_y(&h, "inner"), 0.0);
}

#[test]
fn touch_pan_past_slop_scrolls_without_clicking_and_chains_to_outer() {
    let mut h = harness();
    h.touch_start(1, 80.0, 120.0, 0.0);
    h.touch_move(1, 80.0, 60.0, 16.0);
    h.touch_end(1, 80.0, 60.0, 32.0);
    assert_eq!(h.state().clicks, 0);
    assert!(element_scroll_y(&h, "inner") >= 59.0);

    h.touch_start(2, 80.0, 120.0, 100.0);
    h.touch_move(2, 80.0, -500.0, 116.0);
    h.touch_move(2, 80.0, -600.0, 132.0);
    h.touch_end(2, 80.0, -600.0, 148.0);
    assert!(
        h.viewport_scroll().1 > 0.0,
        "expected the window to scroll after inner reached its end: inner={} window={}",
        element_scroll_y(&h, "inner"),
        h.viewport_scroll().1,
    );
}

#[test]
fn touch_action_none_bypasses_pan_and_routes_direct_pointer_drag() {
    let mut h = harness();
    let drag_box = node_by_class(&h, "drag-box");
    let (x, y, _, _) = h.painted_rect(drag_box).expect("drag box rect");
    h.touch_start(7, x + 20.0, y + 20.0, 0.0);
    h.touch_move(7, x + 20.0, y - 40.0, 16.0);
    h.touch_move(7, x + 20.0, y - 80.0, 32.0);
    h.touch_end(7, x + 20.0, y - 80.0, 48.0);
    assert!(h.state().drag_moves >= 2);
    assert_eq!(h.viewport_scroll().1, 0.0);
}

#[test]
fn a_finger_clicks_when_it_is_lifted_and_only_where_it_came_down() {
    // Whether the page could scroll from there or not.
    for style in ["", ".plain { touch-action: none; }"] {
        let mut h = harness_with(style);
        let button = node_by_class(&h, "plain");
        let (x, y, _, _) = h.painted_rect(button).expect("button rect");
        let (x, y) = (x + 20.0, y + 20.0);
        h.touch_start(1, x, y, 0.0);
        assert_eq!(h.state().button_clicks, 0, "{style}");
        h.touch_end(1, x + 2.0, y, 40.0);
        assert_eq!(h.state().button_clicks, 1, "{style}");
        h.touch_start(2, x, y, 100.0);
        h.touch_move(2, x + 60.0, y, 120.0);
        h.touch_move(2, x, y, 140.0);
        h.touch_end(2, x, y, 160.0);
        assert_eq!(h.state().button_clicks, 1, "{style}");
    }
}

#[test]
fn touch_inertia_coasts_interrupts_on_touch_and_respects_reduced_motion() {
    let mut h = harness();
    h.touch_start(1, 80.0, 120.0, 0.0);
    h.touch_move(1, 80.0, 70.0, 16.0);
    h.touch_move(1, 80.0, 20.0, 32.0);
    h.touch_end(1, 80.0, 20.0, 40.0);
    // The desktop says that the finger has left once it was lifted.
    h.touch_cancel(1);
    let after_release = element_scroll_y(&h, "inner");
    assert!(h.step_touch_inertia(56.0));
    let after_coast = element_scroll_y(&h, "inner");
    assert!(after_coast > after_release);

    h.touch_start(2, 80.0, 60.0, 70.0);
    assert!(!h.step_touch_inertia(86.0));
    h.touch_end(2, 80.0, 60.0, 90.0);

    let mut reduced = harness();
    reduced.set_system_preferences(Preferences {
        motion: Motion::Reduced,
        ..Preferences::default()
    });
    reduced.touch_start(1, 80.0, 120.0, 0.0);
    reduced.touch_move(1, 80.0, 70.0, 16.0);
    reduced.touch_move(1, 80.0, 20.0, 32.0);
    reduced.touch_end(1, 80.0, 20.0, 40.0);
    assert!(!reduced.step_touch_inertia(56.0));
}

#[test]
fn multitouch_cancels_active_pan_cleanly() {
    let mut h = harness();
    h.touch_start(1, 80.0, 120.0, 0.0);
    h.touch_start(2, 120.0, 120.0, 8.0);
    h.touch_move(1, 80.0, 40.0, 24.0);
    h.touch_end(1, 80.0, 40.0, 40.0);
    h.touch_end(2, 120.0, 120.0, 48.0);
    assert_eq!(h.state().clicks, 0);
    assert_eq!(element_scroll_y(&h, "inner"), 0.0);
}

#[test]
fn scrollbar_drag_and_track_click_follow_jump_default_and_shift_page_step() {
    let mut h = harness();
    let inner = node_by_class(&h, "inner");
    let bar = h
        .scrollbars()
        .into_iter()
        .find(|b| b.target == ScrollTarget::Element(inner) && b.axis == ScrollAxis::Vertical)
        .expect("inner vertical scrollbar");

    let thumb_cx = bar.thumb_rect.0 + bar.thumb_rect.2 * 0.5;
    let thumb_cy = bar.thumb_rect.1 + bar.thumb_rect.3 * 0.5;
    h.press_at(thumb_cx, thumb_cy);
    h.move_to(thumb_cx, thumb_cy + 40.0);
    h.release_at(thumb_cx, thumb_cy + 40.0);
    assert_eq!(h.state().clicks, 0);
    let dragged = element_scroll_y(&h, "inner");
    assert!(dragged > 50.0, "expected thumb drag to scroll, got {dragged}");

    let bottom_y = bar.track_rect.1 + bar.track_rect.3 - 4.0;
    h.press_at(thumb_cx, bottom_y);
    h.release_at(thumb_cx, bottom_y);
    let jumped = element_scroll_y(&h, "inner");
    assert!(
        (jumped - bar.range).abs() < 25.0,
        "expected default track click to jump near end ({}), got {jumped}",
        bar.range
    );

    h.set_modifiers(Modifiers {
        shift: true,
        ..Modifiers::NONE
    });
    let top_y = bar.track_rect.1 + 4.0;
    h.press_at(thumb_cx, top_y);
    h.release_at(thumb_cx, top_y);
    let stepped = element_scroll_y(&h, "inner");
    assert!(
        stepped > 0.0 && stepped < jumped,
        "expected Shift+Click to page-step up from {jumped}, got {stepped}"
    );
}

#[test]
fn keyboard_scrolls_container_when_unclaimed_and_respects_interactive_focus() {
    let mut h = harness();
    h.move_to(80.0, 40.0);
    h.press_key(&KeyPress::new(Key::Named(NamedKey::PageDown)));
    let after_page = element_scroll_y(&h, "inner");
    assert!(after_page > 80.0);

    h.press_key(&KeyPress::new(Key::Named(NamedKey::End)));
    let at_end = element_scroll_y(&h, "inner");
    assert!(at_end > after_page);

    h.press_key(&KeyPress::new(Key::Named(NamedKey::Home)));
    assert_eq!(element_scroll_y(&h, "inner"), 0.0);

    h.press_key(&KeyPress::new(Key::Named(NamedKey::ArrowDown)));
    assert_eq!(element_scroll_y(&h, "inner"), 48.0);

    let btn = node_by_class(&h, "plain");
    let (bx, by, bw, bh) = h.painted_rect(btn).expect("button rect");
    h.click_at(bx + bw * 0.5, by + bh * 0.5);
    let before_space = h.viewport_scroll().1;
    h.press_key(&KeyPress::new(Key::Named(NamedKey::Space)));
    assert_eq!(h.viewport_scroll().1, before_space);
}
