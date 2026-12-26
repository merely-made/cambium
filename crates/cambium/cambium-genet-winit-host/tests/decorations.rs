use cambium::{
    AnyView, GenetCtx, GenetElement, PointerButton, PointerEvent, clickable, el, on_click,
    on_pointer, text,
};
use cambium_genet_winit_host::{AppRegion, Harness, WindowCommand, WindowCommands};

#[derive(Default)]
struct App {
    window: WindowCommands,
    body_clicks: usize,
    bar_clicks: usize,
    help: usize,
    title_presses: Vec<PointerButton>,
    title_vetoes: bool,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Logic = fn(&App) -> Child;

fn root(state: &App) -> Child {
    let vetoes = state.title_vetoes;
    let bar_clicked = |s: &mut App, _| s.bar_clicks += 1;
    Box::new(el(
        "div",
        (
            on_click(
                el(
                    "div",
                    (
                        on_pointer(
                            el("div", text("title")).attr("class", "caption-title"),
                            move |s: &mut App, e: PointerEvent| {
                                s.title_presses.push(e.button);
                                if vetoes {
                                    e.prop.prevent_default();
                                }
                            },
                        ),
                        clickable(
                            el("button", text("x"))
                                .attr("class", "caption")
                                .attr("aria-label", "Close"),
                            |s: &mut App, _| s.window.close(),
                        ),
                        clickable(
                            el("button", text("?")).attr("class", "help"),
                            |s: &mut App, _| s.help += 1,
                        ),
                    ),
                )
                .attr("class", "bar"),
                bar_clicked,
            ),
            clickable(
                el("div", text("body")).attr("class", "body"),
                |s: &mut App, _| s.body_clicks += 1,
            ),
        ),
    ))
}

const SHEET: &str = "
.bar { --app-region: drag; display: flex; width: 400px; height: 30px; }
.caption-title { width: 300px; height: 30px; }
.caption { --app-region: no-drag; width: 40px; height: 30px; }
.help { width: 40px; height: 30px; }
.body { width: 400px; height: 200px; }
";

fn harness() -> Harness<App, Logic, Child> {
    let mut h = Harness::with_commands(SHEET, root as Logic, |commands| App {
        window: commands.clone(),
        ..App::default()
    });
    h.layout_at(400.0, 300.0);
    h
}

#[test]
fn the_bar_is_a_drag_surface_and_the_body_is_not() {
    let h = harness();
    assert_eq!(h.app_region_at(100.0, 10.0), AppRegion::Drag);
    assert_eq!(h.app_region_at(100.0, 150.0), AppRegion::NoDrag);
}

#[test]
fn a_caption_button_carves_a_hole_in_the_bar() {
    let h = harness();
    assert_eq!(
        h.app_region_at(320.0, 10.0),
        AppRegion::NoDrag,
        "the button is inside the bar but must not drag it",
    );
}

#[test]
fn pressing_the_bar_drags_the_window() {
    let mut h = harness();
    h.press_at(100.0, 10.0);
    assert_eq!(h.performed(), &[WindowCommand::Drag]);
}

#[test]
fn pressing_the_body_drags_nothing() {
    let mut h = harness();
    h.click_at(100.0, 150.0);
    assert!(h.performed().is_empty());
    assert_eq!(h.state().body_clicks, 1, "the click still reached the DOM");
}

#[test]
fn a_press_that_drags_the_window_is_no_click() {
    let mut h = harness();
    h.click_at(100.0, 10.0);
    assert_eq!(h.performed(), &[WindowCommand::Drag]);
    assert_eq!(h.state().bar_clicks, 0);
    h.release_at(100.0, 10.0);
    assert_eq!(h.state().bar_clicks, 0);
}

#[test]
fn a_control_in_the_bar_that_does_not_say_no_drag_can_be_clicked() {
    let mut h = harness();
    assert_eq!(h.app_region_at(350.0, 10.0), AppRegion::Drag);
    h.click_at(350.0, 10.0);
    assert!(h.performed().is_empty());
    assert_eq!(h.state().help, 1);
}

#[test]
fn pressing_a_caption_button_runs_its_verb_without_dragging() {
    let mut h = harness();
    h.press_at(320.0, 10.0);
    h.release_at(320.0, 150.0);
    assert!(h.performed().is_empty(), "let go beside it");

    h.press_at(320.0, 10.0);
    h.release_at(320.0, 10.0);
    assert_eq!(
        h.performed(),
        &[WindowCommand::Close],
        "the button's verb ran and nothing dragged",
    );
}

#[test]
fn double_clicking_the_bar_toggles_maximize() {
    let mut h = harness();
    h.press_at(100.0, 10.0);
    h.release_at(100.0, 10.0);
    h.press_at(100.0, 10.0);

    assert_eq!(
        h.performed(),
        &[WindowCommand::Drag, WindowCommand::ToggleMaximize],
        "the first press drags, the second completes a double-click",
    );
}

#[test]
fn right_click_raises_the_system_menu_only_on_the_bar() {
    let mut h = harness();
    h.right_press_at(100.0, 150.0);
    assert!(h.performed().is_empty(), "content has no system menu");

    h.right_press_at(100.0, 10.0);
    assert_eq!(h.performed(), &[WindowCommand::ShowSystemMenu]);
}

#[test]
fn the_command_handle_is_shared_not_copied() {
    let mut h = harness();
    h.update(|s| s.window.minimize());
    assert!(h.performed().is_empty());

    h.press_at(100.0, 150.0);
    assert!(h.performed().contains(&WindowCommand::Minimize));
}

#[test]
fn a_right_press_on_the_bar_reaches_the_view_and_still_raises_the_menu() {
    let mut h = harness();
    h.right_click_at(100.0, 10.0);

    assert_eq!(
        h.state().title_presses,
        vec![PointerButton::Secondary],
        "the view saw the press, marked as the right button",
    );
    assert_eq!(
        h.performed(),
        &[WindowCommand::ShowSystemMenu],
        "and the frame default still ran",
    );
    assert_eq!(h.pointer_capture(), None, "no drag began");
}

#[test]
fn a_view_can_prevent_the_system_menu() {
    let mut h = harness();
    h.update(|s| s.title_vetoes = true);
    h.right_click_at(100.0, 10.0);

    assert_eq!(h.state().title_presses, vec![PointerButton::Secondary]);
    assert!(
        h.performed().is_empty(),
        "prevent_default suppresses the frame's system menu",
    );
}

#[test]
fn a_right_press_on_the_body_activates_nothing() {
    let mut h = harness();
    h.right_click_at(100.0, 150.0);

    assert!(h.performed().is_empty());
    assert_eq!(
        h.state().body_clicks,
        0,
        "the right button is not a click on the body's clickable",
    );
}
