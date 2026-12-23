use super::*;
use crate::HostTree as _;
use cambium::{
    AnyView, CaretAffinity, Clipboard as _, ClipboardCommand, DispatchOutcome, GenetCtx,
    GenetElement, MemoryClipboard, TextFieldMode, el, lens, on_key, textarea,
};
use std::{cell::RefCell, rc::Rc, sync::Arc};

/// Letters of 20 by 20 in fields that hold three lines of five.
const SHEET: &str = "[role=textbox], #query, #hidden { position: absolute; left: 10px; \
     width: 100px; height: 60px; padding: 0; border: 0; overflow: auto; font: 20px/20px Ahem; \
     white-space: pre-wrap } [role=textbox] { top: 10px } #query { top: 100px } \
     #hidden { top: 200px }";

pub(in crate::input) struct App {
    pub(in crate::input) notes: TextInput,
    /// Down goes through suggestions here.
    pub(in crate::input) query: TextInput,
    picked: usize,
    /// The app paints bullets, and the field knows nothing of it.
    pub(in crate::input) hidden: TextInput,
}

pub(in crate::input) type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
pub(in crate::input) type Logic = fn(&App) -> Child;
pub(in crate::input) type TestHost = Host<App, Logic, Child>;

fn view(app: &App) -> Child {
    let query = el("div", app.query.text().to_owned()).attr("id", "query");
    let hidden = el("input", "\u{2022}".repeat(app.hidden.text().len()));
    Box::new(el(
        "main",
        (
            lens(
                |notes: &mut TextInput| textarea(notes),
                |app: &mut App| &mut app.notes,
            ),
            on_key(query, |app: &mut App, event: KeyEvent| match event.key {
                cambium::Key::Named(cambium::NamedKey::ArrowDown) => app.picked += 1,
                _ => {
                    app.query.apply_key(&event, TextFieldMode::Multiline);
                },
            }),
            on_key(
                hidden.attr("id", "hidden").attr("type", "password"),
                |app: &mut App, event: KeyEvent| {
                    app.hidden.apply_key(&event, TextFieldMode::SingleLine);
                },
            ),
        ),
    ))
}

pub(in crate::input) fn open(notes: &str) -> TestHost {
    let mut state: crate::HostState<App, Logic, Child> = crate::HostState::new();
    state.shared.sheet = SHEET.into();
    state.shared.clipboard = Some(SharedClipboard::new(MemoryClipboard(None)));
    let font = crate::HostFont {
        family: Some("Ahem".into()),
        bytes: include_bytes!("../../../../../../ports/pelt/examples/Ahem.ttf").to_vec(),
    };
    state.set_resources(vec![font], Vec::new());
    state.runner = Some(crate::Runner::new(
        Rc::new(RefCell::new(crate::ScriptedDom::new())),
        view as Logic,
        App {
            notes: TextInput::new(notes),
            query: TextInput::new("aa bb cc"),
            picked: 0,
            hidden: TextInput::new("hunter2"),
        },
    ));
    let mut hooks: crate::HostHooks<App, Logic, Child> = crate::HostHooks::inert();
    hooks.focused_text = Box::new(|runner| {
        let node = runner.focus()?;
        let dom = runner.dom();
        let dom = dom.borrow();
        type Field = (fn(&App) -> &TextInput, fn(&mut App) -> &mut TextInput);
        let (get, get_mut): Field = match dom.attribute(node, &Default::default(), &"id".into()) {
            Some("query") => (|app| &app.query, |app| &mut app.query),
            Some("hidden") => (|app| &app.hidden, |app| &mut app.hidden),
            _ => (|app| &app.notes, |app| &mut app.notes),
        };
        Some(crate::FocusedTextSlot {
            node,
            get: Box::new(get),
            get_mut: Box::new(get_mut),
        })
    });
    let wake = crate::HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
    let mut host = Host::new(crate::HostOptions::default(), None, hooks, state, wake);
    host.relayout(300.0, 300.0);
    host
}

pub(in crate::input) fn app(host: &TestHost) -> &App {
    host.s.runner.as_ref().unwrap().state()
}

/// Presses in a field: the notes, the query and the hidden one stand below each other.
pub(in crate::input) fn press_at(host: &mut TestHost, x: f32, y: f32, count: u8) {
    host.pointer_moved(x, y);
    host.click_again(count);
    host.release();
}

fn place(host: &mut TestHost, byte: usize) {
    host.s.runner.as_mut().unwrap().update(|app| {
        let at = CaretPosition {
            byte,
            ..Default::default()
        };
        app.notes.apply(TextCommand::SetSelection(CaretSelection {
            anchor: at,
            focus: at,
        }));
    });
    host.relayout(300.0, 300.0);
}

pub(in crate::input) fn focused(notes: &str, byte: usize) -> TestHost {
    let mut host = open(notes);
    press_at(&mut host, 15.0, 15.0, 1);
    place(&mut host, byte);
    host
}

fn caret(host: &TestHost) -> usize {
    app(host).notes.caret_selection().focus.byte
}

fn typed(host: &mut TestHost, keys: &[NamedKey]) -> Vec<usize> {
    let mut went = Vec::new();
    for key in keys {
        host.key(&KeyPress::named(*key));
        went.push(caret(host));
    }
    went
}

const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..Modifiers::NONE
};
const CTRL: Modifiers = Modifiers {
    ctrl: true,
    ..Modifiers::NONE
};

fn chord(host: &mut TestHost, letter: &str) {
    host.key(&KeyPress::character(letter).with_modifiers(CTRL));
}

pub(in crate::input) fn clipboard(host: &TestHost) -> Option<String> {
    let mut clipboard = host.s.shared.clipboard.clone().unwrap();
    clipboard.read_text().ok()
}

#[test]
fn keys_go_by_painted_lines_and_keep_their_place_across() {
    use NamedKey::{ArrowDown, ArrowUp, End, Home};
    // Painted as "aa bb ", "cc" and "dd".
    let mut host = focused("aa bb cc\ndd", 4);
    assert_eq!(
        typed(
            &mut host,
            &[ArrowDown, ArrowDown, ArrowDown, ArrowUp, ArrowUp]
        ),
        [8, 11, 11, 8, 4]
    );
    assert_eq!(typed(&mut host, &[End, End]), [6, 6]);
    assert_eq!(
        app(&host).notes.caret_selection().focus.affinity,
        CaretAffinity::Upstream,
        "at the end of the first line, not at the start of the second"
    );
    assert_eq!(typed(&mut host, &[Home, ArrowDown, End]), [0, 6, 8]);

    let mut host = focused("aa bb cc\ndd", 4);
    typed(&mut host, &[ArrowDown]);
    host.key(&KeyPress::character("x"));
    assert_eq!(app(&host).notes.text(), "aa bb ccx\ndd");
    assert_eq!(
        typed(&mut host, &[ArrowUp]),
        [3],
        "up from where the letter was typed"
    );
}

#[test]
fn a_page_is_what_the_field_shows() {
    use NamedKey::{PageDown, PageUp};
    let mut host = focused("a\nb\nc\nd\ne\nf\ng\nh", 0);
    let mut keys = vec![PageDown; 5];
    keys.push(PageUp);
    assert_eq!(typed(&mut host, &keys), [4, 8, 12, 14, 15, 10]);
}

#[test]
fn a_key_that_an_app_takes_for_itself_leaves_the_caret() {
    let mut host = open("");
    press_at(&mut host, 15.0, 105.0, 1);
    let query = |host: &TestHost| app(host).query.caret_selection().focus.byte;
    assert_eq!(query(&host), 0);
    host.key(&KeyPress::named(NamedKey::ArrowDown));
    assert_eq!((app(&host).picked, query(&host)), (1, 0));
    host.key(&KeyPress::named(NamedKey::End));
    assert_eq!(query(&host), 6, "the end of the painted line");
}

#[test]
fn presses_take_a_place_a_word_or_a_paragraph() {
    let mut host = focused("aa bb cc\ndd ee", 0);
    let chosen = |host: &TestHost| app(host).notes.selected_text().to_owned();
    press_at(&mut host, 75.0, 15.0, 1);
    assert_eq!((caret(&host), chosen(&host)), (3, String::new()));
    press_at(&mut host, 75.0, 15.0, 2);
    assert_eq!(chosen(&host), "bb");
    press_at(&mut host, 75.0, 15.0, 3);
    assert_eq!(chosen(&host), "aa bb cc");
    press_at(&mut host, 75.0, 15.0, 1);
    assert_eq!(chosen(&host), "");
}

#[test]
fn a_drag_after_a_double_press_goes_by_words() {
    let mut host = focused("aa bb cc\ndd ee", 0);
    let chosen = |host: &TestHost| app(host).notes.selected_text().to_owned();
    host.pointer_moved(75.0, 15.0);
    host.click_again(2);
    host.pointer_moved(15.0, 35.0);
    assert_eq!(chosen(&host), "bb cc");
    host.pointer_moved(15.0, 15.0);
    assert_eq!(chosen(&host), "aa bb", "the first word stays");
    host.release();
    host.pointer_moved(15.0, 55.0);
    assert_eq!(chosen(&host), "aa bb");
}

#[test]
fn a_press_with_shift_grows_the_selection() {
    let mut host = focused("aa bb cc\ndd ee", 1);
    let chosen = |host: &TestHost| app(host).notes.selected_text().to_owned();
    host.s.modifiers = SHIFT;
    press_at(&mut host, 15.0, 35.0, 1);
    assert_eq!(chosen(&host), "a bb ");
    press_at(&mut host, 15.0, 55.0, 1);
    assert_eq!(chosen(&host), "a bb cc\n");
    // A drag that follows starts where the selection does.
    host.click_again(1);
    host.pointer_moved(75.0, 15.0);
    host.release();
    assert_eq!(chosen(&host), "a ");

    let mut host = open("aa bb");
    host.s.modifiers = SHIFT;
    press_at(&mut host, 35.0, 15.0, 1);
    assert_eq!(chosen(&host), "", "the field did not have the focus before");
    assert_eq!(caret(&host), 1);
}

#[test]
fn text_goes_to_the_clipboard_and_back() {
    let mut host = focused("aa bb cc", 0);
    press_at(&mut host, 75.0, 15.0, 2);
    chord(&mut host, "c");
    assert_eq!(clipboard(&host).as_deref(), Some("bb"));
    assert_eq!(app(&host).notes.text(), "aa bb cc");
    press_at(&mut host, 15.0, 15.0, 2);
    chord(&mut host, "x");
    assert_eq!(clipboard(&host).as_deref(), Some("aa"));
    assert_eq!(app(&host).notes.text(), " bb cc");
    // The letter in the place of V on a Cyrillic layout.
    let paste = KeyPress::character("\u{43c}").with_modifiers(CTRL);
    host.key(&paste.with_letter_at(Some('v')));
    assert_eq!(app(&host).notes.text(), "aa bb cc");
    chord(&mut host, "z");
    assert_eq!(app(&host).notes.text(), " bb cc", "one step back");
}

#[test]
fn nothing_leaves_a_field_that_an_app_hides() {
    let mut host = open("");
    host.s.shared.clipboard = Some(SharedClipboard::new(MemoryClipboard(Some("x".into()))));
    press_at(&mut host, 15.0, 205.0, 1);
    assert!(focus_is_secret(host.s.runner.as_ref().unwrap()));
    chord(&mut host, "a");
    assert_eq!(app(&host).hidden.selected_text(), "hunter2");
    chord(&mut host, "c");
    chord(&mut host, "x");
    assert_eq!(clipboard(&host).as_deref(), Some("x"));
    assert_eq!(app(&host).hidden.text(), "hunter2");
    chord(&mut host, "v");
    assert_eq!(app(&host).hidden.text(), "x");
}

#[test]
fn a_platform_can_ask_for_copy_and_paste_by_name() {
    let mut host = focused("aa bb cc", 0);
    let brought = SharedClipboard::new(MemoryClipboard(Some("1\r\n2".into())));
    assert_eq!(
        host.use_clipboard(ClipboardCommand::Copy, &brought),
        DispatchOutcome::Unchanged,
        "nothing is selected"
    );
    assert_eq!(
        host.use_clipboard(ClipboardCommand::Paste, &brought),
        DispatchOutcome::Handled
    );
    assert_eq!(app(&host).notes.text(), "1\n2aa bb cc");
    press_at(&mut host, 15.0, 15.0, 2);
    host.use_clipboard(ClipboardCommand::Cut, &brought);
    assert_eq!(brought.clone().read_text().as_deref(), Ok("1"));
    assert_eq!(app(&host).notes.text(), "\n2aa bb cc");
    assert_eq!(clipboard(&host), None, "the window's own is left alone");
}
