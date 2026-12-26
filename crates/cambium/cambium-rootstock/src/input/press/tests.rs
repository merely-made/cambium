//! A press, and the click that comes once the button is let go.
use super::*;
use crate::HostTree as _;
use cambium::{
    AnyView, GenetCtx, GenetElement, TextFieldMode, TextInput, button_with, el, on_click, on_focus,
    on_key, on_pointer,
};
use layout_dom_api::LayoutDom as _;
use paint_list_api::{PaintCmd, PaintList as _};
use std::{cell::RefCell, rc::Rc, sync::Arc};

/// Rows of 200 by 20, with parts of 50 by 20 in them.
const SHEET: &str = "main > * { display: flex; width: 200px; height: 20px; padding: 0; border: 0; \
     font: 20px/20px Ahem } main > * > * { flex: none; width: 50px; height: 20px; padding: 0; \
     border: 0 }";

#[derive(Default)]
struct App {
    heard: Vec<&'static str>,
    /// The button writes its label another way while it has the focus.
    focused: bool,
    without_one: bool,
    /// The row that can be dragged keeps the release to itself.
    keeps: bool,
    writing: bool,
    note: TextInput,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Logic = fn(&App) -> Child;
type TestHost = Host<App, Logic, Child>;

fn hear(name: &'static str) -> impl Fn(&mut App, PointerClick) + 'static {
    move |app, _| app.heard.push(name)
}

fn view(app: &App) -> Child {
    // Two types, so that one takes the other's place.
    let label: Child = match app.focused {
        true => Box::new(el("b", String::from("Sa")).attr("id", "label")),
        false => Box::new(el("span", "Sa").attr("id", "label")),
    };
    let save = button_with((label, el("span", "ve")), hear("save"));
    let save = on_focus(save.attr("id", "save"), |app: &mut App, focus| {
        app.focused = focus.phase == cambium::FocusPhase::Gained;
    });
    let one = (!app.without_one).then(|| button_with("1", hear("one")).attr("id", "one"));
    let two = button_with("2", hear("two")).attr("id", "two");
    let card = on_click(el("div", (one, two)).attr("id", "card"), hear("card"));
    let row = on_click(el("div", "").attr("id", "row"), hear("row"));
    let row = on_pointer(row, |app: &mut App, event: PointerEvent| {
        app.heard.push(match event.phase {
            PointerPhase::Down => "down",
            PointerPhase::Move => "move",
            PointerPhase::Up => "up",
            PointerPhase::Cancel => "cancel",
        });
        if app.keeps && event.phase == PointerPhase::Up {
            event.prop.prevent_default();
        }
    });
    let note = el("div", app.note.text().to_owned()).attr("id", "note");
    let note = on_key(note, |app: &mut App, event| {
        app.note.apply_key(&event, TextFieldMode::SingleLine);
    });
    let note = on_click(note, |app: &mut App, _: PointerClick| app.writing = true);
    Box::new(el("main", (save, card, row, note)))
}

/// Where the rows are.
const SAVE: (f32, f32) = (10.0, 10.0);
const CARD: (f32, f32) = (10.0, 30.0);
const ROW: (f32, f32) = (10.0, 50.0);
const NOTE: (f32, f32) = (45.0, 70.0);

fn open() -> TestHost {
    open_with("")
}

fn open_with(more: &str) -> TestHost {
    let mut state: crate::HostState<App, Logic, Child> = crate::HostState::new();
    state.shared.sheet = format!("{SHEET} {more}").into();
    let font = crate::HostFont {
        family: Some("Ahem".into()),
        bytes: include_bytes!("../../../../../../ports/pelt/examples/Ahem.ttf").to_vec(),
    };
    state.set_resources(vec![font], Vec::new());
    state.runner = Some(crate::Runner::new(
        Rc::new(RefCell::new(crate::ScriptedDom::new())),
        view as Logic,
        App {
            note: TextInput::new("words"),
            ..App::default()
        },
    ));
    let mut hooks: crate::HostHooks<App, Logic, Child> = crate::HostHooks::inert();
    hooks.focused_text = Box::new(|runner| {
        Some(crate::FocusedTextSlot {
            node: runner.focus().filter(|_| runner.state().writing)?,
            get: Box::new(|app: &App| &app.note),
            get_mut: Box::new(|app: &mut App| &mut app.note),
        })
    });
    let wake = crate::HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
    let mut host = Host::new(crate::HostOptions::default(), None, hooks, state, wake);
    host.relayout(300.0, 200.0);
    host
}

/// Shows a frame. A native window takes what is under the pointer from the one on screen.
fn show(host: &mut TestHost, native: bool) {
    host.relayout(300.0, 200.0);
    if native {
        host.s.native_receiving = true;
        host.s.displayed_input = Some(host.prepare_input_snapshot().0);
    }
}

impl TestHost {
    fn at(&mut self, (x, y): (f32, f32)) -> &mut Self {
        self.pointer_moved(x, y);
        self
    }

    fn change(&mut self, change: impl FnOnce(&mut App)) {
        self.s.runner.as_mut().unwrap().update(change);
    }

    fn heard(&mut self) -> Vec<&'static str> {
        let mut heard = Vec::new();
        self.change(|app| heard = std::mem::take(&mut app.heard));
        heard
    }

    fn find(&self, id: &str) -> NodeId {
        let runner = self.s.runner.as_ref().unwrap();
        let dom = runner.dom();
        let dom = dom.borrow();
        let window = crate::WindowDom::new(&dom, runner.mount());
        let mut nodes = window.members().map(crate::window_dom::WindowMember::node);
        nodes
            .find(|node| window.attribute(*node, &Default::default(), &"id".into()) == Some(id))
            .unwrap()
    }
}

#[test]
fn a_click_comes_when_the_button_is_let_go() {
    let mut host = open();
    host.at(SAVE).press();
    assert!(host.heard().is_empty());
    let save = host.find("save");
    assert_eq!(host.s.runner.as_ref().unwrap().focus(), Some(save));
    host.release();
    assert_eq!(host.heard(), ["save"]);
    host.release();
    assert!(host.heard().is_empty());
}

#[test]
fn letting_go_elsewhere_calls_it_off() {
    let mut host = open();
    host.at(SAVE).press();
    host.at(NOTE).release();
    assert!(host.heard().is_empty());
    host.at(SAVE).press();
    host.at(NOTE).at(SAVE).release();
    assert_eq!(host.heard(), ["save"], "coming back makes it good again");

    host.at(SAVE).press();
    host.pointer_left();
    host.release();
    assert!(host.heard().is_empty(), "outside the window");
}

#[test]
fn the_click_goes_to_what_holds_both_ends() {
    let mut host = open();
    host.at((10.0, 10.0)).press();
    host.at((60.0, 10.0)).release();
    assert_eq!(host.heard(), ["save"]);
    host.at((10.0, 30.0)).press();
    host.at((60.0, 30.0)).release();
    assert_eq!(host.heard(), ["card"], "from one button to its neighbour");
}

#[test]
fn a_press_can_change_what_it_lands_on() {
    for native in [false, true] {
        for frame_between in [false, true] {
            let mut host = open();
            show(&mut host, native);
            let label = host.find("label");
            host.at(SAVE).press();
            assert_ne!(host.find("label"), label);
            if frame_between {
                show(&mut host, native);
            }
            host.release();
            assert_eq!(host.heard(), ["save"], "{native} {frame_between}");
        }
    }
}

#[test]
fn what_is_gone_leaves_its_click_to_nobody() {
    for native in [false, true] {
        for frame_between in [false, true] {
            let mut host = open();
            show(&mut host, native);
            host.at(CARD).press();
            host.change(|app| app.without_one = true);
            if frame_between {
                show(&mut host, native);
            }
            host.release();
            assert!(host.heard().is_empty(), "{native} {frame_between}");
        }
    }
}

#[test]
fn a_handler_can_keep_the_release_to_itself() {
    let mut host = open();
    host.at(ROW).press();
    host.at((12.0, 50.0)).release();
    assert_eq!(host.heard(), ["down", "move", "up", "row"]);
    host.change(|app| app.keeps = true);
    host.at(ROW).click();
    assert_eq!(host.heard(), ["down", "up"]);
}

#[test]
fn a_cancelled_press_clicks_nothing() {
    let mut host = open();
    host.at(ROW).press();
    host.cancel_pointer();
    host.release();
    assert_eq!(host.heard(), ["down", "cancel"]);
    host.at(SAVE).press();
    host.call_off_click();
    host.release();
    assert!(host.heard().is_empty());
}

#[test]
fn only_the_button_and_pointer_that_pressed_click() {
    let mut host = open();
    host.at(SAVE).press();
    host.pointer_press(PointerButton::Secondary);
    host.release_button(PointerButton::Secondary);
    assert!(host.heard().is_empty());
    let first = std::mem::replace(&mut host.s.pointer_id, 7);
    host.release();
    assert!(host.heard().is_empty());
    host.s.pointer_id = first;
    host.release();
    assert_eq!(host.heard(), ["save"]);
}

#[test]
fn a_finger_that_moves_on_does_not_tap() {
    let mut host = open();
    for (moves, heard) in [(8.0, &["save"][..]), (20.0, &[])] {
        host.at(SAVE).press();
        host.click_only_within(15.0);
        host.at((SAVE.0 + moves, SAVE.1)).at(SAVE).release();
        assert_eq!(host.heard(), heard);
    }
    host.at(SAVE).press();
    host.at((SAVE.0 + 20.0, SAVE.1)).release();
    assert_eq!(host.heard(), ["save"], "a mouse can go anywhere on it");
}

#[test]
fn a_click_can_make_a_field_of_what_was_pressed() {
    let mut host = open();
    host.at(NOTE).press();
    let caret = |host: &TestHost| {
        let app = host.s.runner.as_ref().unwrap().state();
        (app.writing, app.note.caret_selection().focus.byte)
    };
    assert_eq!(caret(&host), (false, 5));
    host.release();
    assert_eq!(
        caret(&host),
        (true, 2),
        "the caret goes where the press was"
    );
    host.at((85.0, 70.0)).press();
    assert_eq!(caret(&host), (true, 4), "and from then on at once");
}

#[test]
fn a_window_without_the_keyboard_draws_no_caret() {
    let mut host = open();
    host.at(NOTE).press();
    host.release();
    let carets = |host: &mut TestHost| {
        let list = host.emit_paint_list(300.0, 200.0, None).unwrap();
        let caret = |command: &&PaintCmd| match command {
            PaintCmd::DrawRect(rect) => rect.placement.bounds.width() == 2.0,
            _ => false,
        };
        list.commands().iter().filter(caret).count()
    };
    assert_eq!(carets(&mut host), 1);
    host.set_window_focus(false);
    assert_eq!(carets(&mut host), 0);
    host.set_window_focus(true);
    assert_eq!(carets(&mut host), 1);
}

#[test]
fn a_sheet_sees_what_is_held_down_and_what_shows_the_focus() {
    let mut host = open_with(
        "#card:active, #save:active { width: 150px } #one:focus-visible { width: 60px } \
         #card:focus-within { height: 30px }",
    );
    let size = |host: &TestHost, id| {
        let runner = host.s.runner.as_ref().unwrap();
        let dom = runner.dom();
        let dom = dom.borrow();
        let window = crate::WindowDom::new(&dom, runner.mount());
        let layout = host.s.layout.as_ref().unwrap();
        let (_, _, width, height) = layout.painted_rect(&window, host.find(id)).unwrap();
        (width, height)
    };
    assert_eq!(size(&host, "card"), (200.0, 20.0));
    host.at(CARD).press();
    assert_eq!(size(&host, "card"), (150.0, 30.0));
    assert_eq!(size(&host, "save"), (200.0, 20.0));
    assert_eq!(size(&host, "one"), (50.0, 20.0));
    host.release();
    assert_eq!(size(&host, "card"), (200.0, 30.0));

    // A key that does nothing else.
    host.key(&crate::KeyPress::named(NamedKey::ArrowDown));
    assert_eq!(size(&host, "one"), (60.0, 20.0));
    host.set_window_focus(false);
    assert_eq!(
        size(&host, "one"),
        (50.0, 20.0),
        "the keyboard is elsewhere"
    );
    host.set_window_focus(true);
    assert_eq!(size(&host, "one"), (60.0, 20.0));
    host.at(CARD).press();
    host.call_off_click();
    assert_eq!(size(&host, "card"), (200.0, 30.0));
}
