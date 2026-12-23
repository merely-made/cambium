//! What a browser does in its own field is handed on to the app's, which then says how both
//! are to look.
use super::{InputTarget, reader_act};
use crate::a11y::{Field, Held, MirrorHandle};
use crate::field_text::held_text;
use crate::mirror::FieldKind;
use crate::{MountLifetime, surface::WebWindow};
use cambium::{
    Clipboard, ClipboardCommand, CompositionEvent, MemoryClipboard, SharedClipboard, TextFieldMode,
    clipboard_command_from_key, text_command_from_key,
};
use cambium_rootstock::{
    A11yAction, FocusedField, Host, HostWindow, Key, KeyPress, Modifiers, NamedKey,
    meristem_bounds::RootView,
};
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::prelude::Closure;
use web_sys::{ClipboardEvent, EventTarget, InputEvent, KeyboardEvent};

/// Who acts on a key that is pressed in a browser's field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KeyGoes {
    /// Only the browser, which then changes its field or tells of a copy, a cut or a paste.
    ToBrowser,
    /// Only the app.
    ToApp,
    /// The app, and the browser if it knows a use for it.
    ToBoth,
}

/// Letters are left to the browser, which may make something else of them. It does nothing with an
/// event that a script made.
pub(super) fn key_goes(event: &KeyboardEvent, press: &KeyPress, field: Option<&Field>) -> KeyGoes {
    let Some(field) = field.filter(|_| event.is_trusted()) else {
        // A key without a name is of no use to an app.
        return if press.modifiers.is_command_chord() || press.key == Key::Named(NamedKey::Other) {
            KeyGoes::ToBoth
        } else {
            KeyGoes::ToApp
        };
    };
    let Modifiers {
        ctrl, alt, meta, ..
    } = press.modifiers;
    let typed = match press.key {
        Key::Dead | Key::Unidentified => true,
        // Alt makes letters of its own on a Mac, and with Ctrl wherever a keyboard has AltGr.
        Key::Character(_) | Key::Named(NamedKey::Space) => {
            event.get_modifier_state("AltGraph") || (!ctrl && !meta && (!alt || on_apple()))
        },
        Key::Named(_) => false,
    };
    if typed || event.is_composing() || event.key_code() == 229 {
        return KeyGoes::ToBrowser;
    }
    let mode = match field.kind {
        FieldKind::Lines => TextFieldMode::Multiline,
        FieldKind::Line | FieldKind::Password => TextFieldMode::SingleLine,
    };
    let key = press.to_runner_key();
    if key
        .as_ref()
        .is_some_and(|key| clipboard_command_from_key(key).is_some())
    {
        KeyGoes::ToBrowser
    } else if key.is_some_and(|key| text_command_from_key(&key, mode).is_some()) {
        KeyGoes::ToApp
    } else {
        key_goes(event, press, None)
    }
}

fn on_apple() -> bool {
    let platform = web_sys::window().and_then(|window| window.navigator().platform().ok());
    platform.is_some_and(|name| name.starts_with("Mac") || name.starts_with("iP"))
}

fn on<E: FromWasmAbi + 'static>(
    lifetime: &MountLifetime,
    target: &EventTarget,
    name: &'static str,
    mut handler: impl FnMut(E) + 'static,
) -> Result<(), String> {
    let living = lifetime.clone();
    let closure = Closure::<dyn FnMut(E)>::new(move |event: E| {
        if living.admitted() {
            handler(event);
        }
    });
    let callback = closure.as_ref().clone();
    lifetime.listen(target, name, &callback, move || drop(closure))
}

fn focused<State, Logic, V>(host: &Host<State, Logic, V>, id: u64) -> Option<FocusedField>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    host.focused_field().filter(|field| field.node == id)
}

/// Typing reaches an app as keys, which it may put to a use of its own.
fn as_key(how: &str, before: &Held, now: &Held) -> Option<KeyPress> {
    let change = now.since(before)?;
    let selected = change.range == before.range();
    let one = || before.text[change.range.clone()].chars().count() == 1;
    match how {
        "insertText" if selected && change.text == " " => Some(KeyPress::named(NamedKey::Space)),
        "insertText" if selected && !change.text.is_empty() => {
            Some(KeyPress::character(change.text))
        },
        "insertLineBreak" | "insertParagraph" => Some(KeyPress::named(NamedKey::Enter)),
        "deleteContentBackward" if change.text.is_empty() && (selected || one()) => {
            Some(KeyPress::named(NamedKey::Backspace))
        },
        "deleteContentForward" if change.text.is_empty() && (selected || one()) => {
            Some(KeyPress::named(NamedKey::Delete))
        },
        _ => None,
    }
}

/// Hands on a change that the browser made to the field that has the focus.
fn take_over<State, Logic, V>(
    host: &mut Host<State, Logic, V>,
    id: u64,
    field: &Field,
    before: &Held,
    how: &str,
) where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    let now = field.read();
    let app = focused(host, id);
    let shown = app.as_ref().map(|app| held_text(&app.text, field.kind));
    if shown.as_ref().is_some_and(|shown| *shown == now.text) {
        return;
    }
    if let Some(key) = as_key(how, before, &now) {
        host.key(&key);
    } else if let Some(change) = now.since(before) {
        match app {
            Some(app) if shown.as_deref() == Some(&before.text) => {
                let range = Held::range_in(&app.text, change.range);
                host.replace_in_focused_field(range, change.text);
            },
            // The app has changed it meanwhile, and its text stays.
            Some(_) => {},
            // An app that keeps its field to itself is taken to have what it shows. It does not
            // have the masks of a password.
            None if field.kind != FieldKind::Password => {
                host.replace_in_focused_field(change.range, change.text);
            },
            None => {},
        }
    }
    if focused(host, id).is_none() {
        // What such a field makes of it comes with the next frame.
        field.write(&before.text);
    }
}

fn compose<State, Logic, V>(host: &mut Host<State, Logic, V>, id: u64, field: &Field, before: &Held)
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    let now = field.read();
    let mut composed = CompositionEvent::Preedit {
        text: String::new(),
        selection: None,
    };
    if let Some(change) = now.since(before) {
        if change.text.is_empty() {
            // Letters that were there before are gone, which nothing composed can show.
            host.ime(composed);
            take_over(host, id, field, before, "");
            field.begin_composition();
            return;
        }
        if let Some(app) = focused(host, id) {
            let range = Held::range_in(&app.text, change.range.clone());
            let (anchor, caret) = (app.selection.anchor.byte, app.selection.focus.byte);
            if (anchor.min(caret)..anchor.max(caret)) != range {
                host.select_in_focused_field(Held::selection_over(range));
            }
        }
        let caret = now.caret().saturating_sub(change.range.start);
        let caret = caret.min(change.text.len());
        composed = CompositionEvent::Preedit {
            text: change.text.to_owned(),
            selection: Some((caret, caret)),
        };
    }
    host.ime(composed);
}

pub(super) fn listen<State, Logic, V>(
    mirror: &MirrorHandle,
    host: &InputTarget<State, Logic, V>,
    window: &WebWindow,
    lifetime: &MountLifetime,
) -> Result<(), String>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    let root: &EventTarget = mirror.root.as_ref();

    let (m, h, w) = (mirror.clone(), host.clone(), window.clone());
    on(lifetime, root, "input", move |e: InputEvent| {
        let Some((id, field)) = m.field_of(e.target()) else {
            return;
        };
        if let Some(before) = field.composing() {
            h(&mut |host| compose(host, id, &field, &before));
        } else {
            let before = field.held();
            let mut elsewhere = false;
            h(&mut |host| {
                elsewhere = host.focused_id() != Some(id);
                if !elsewhere {
                    take_over(host, id, &field, &before, &e.input_type());
                    m.show(host);
                }
            });
            // A browser can fill in fields that do not have the focus.
            if elsewhere {
                let text = field.read().text;
                field.write(&before.text);
                if let Some(request) = m.request_of(e.target(), A11yAction::SetText(text)) {
                    reader_act(&h, &m, request);
                }
            }
        }
        w.request_redraw();
    })?;

    // The browser's own history knows nothing of what the app does.
    let (m, h, w) = (mirror.clone(), host.clone(), window.clone());
    on(lifetime, root, "beforeinput", move |e: InputEvent| {
        let letter = match e.input_type().as_str() {
            "historyUndo" => "z",
            "historyRedo" => "y",
            _ => return,
        };
        if m.field_of(e.target()).is_none() {
            return;
        }
        e.prevent_default();
        let key = KeyPress::character(letter).with_modifiers(Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        });
        h(&mut |host| {
            host.key(&key);
            m.show(host);
        });
        w.request_redraw();
    })?;

    let document = mirror.root.owner_document().ok_or("no document")?;
    let (m, h, w) = (mirror.clone(), host.clone(), window.clone());
    let d = document.clone();
    on(
        lifetime,
        document.as_ref(),
        "selectionchange",
        move |_: web_sys::Event| {
            let Some((id, field)) = m.field_of(d.active_element().map(Into::into)) else {
                return;
            };
            let before = field.held();
            if field.composing().is_some() || field.selected() == before.selected {
                return;
            }
            let now = field.read();
            if now.text != before.text {
                // The change itself is told of by an `input`, which needs to know from what.
                field.hold(before);
                return;
            }
            h(&mut |host| {
                if let Some(app) = focused(host, id) {
                    host.select_in_focused_field(now.selection_in(&app.text));
                    m.show(host);
                }
            });
            w.request_redraw();
        },
    )?;

    let (m, h) = (mirror.clone(), host.clone());
    on(
        lifetime,
        root,
        "compositionstart",
        move |e: web_sys::CompositionEvent| {
            let Some((id, field)) = m.field_of(e.target()) else {
                return;
            };
            field.read();
            field.begin_composition();
            h(&mut |host| {
                if focused(host, id).is_none() {
                    return;
                }
                if let Some((x, y, width, height)) = host.focused_caret_rect() {
                    let zoom = host.ui_zoom();
                    let _ = m.align(&field, (x * zoom, y * zoom, width * zoom, height * zoom));
                }
            });
        },
    )?;

    let (m, h, w) = (mirror.clone(), host.clone(), window.clone());
    on(
        lifetime,
        root,
        "compositionend",
        move |e: web_sys::CompositionEvent| {
            let Some((id, field)) = m.field_of(e.target()) else {
                return;
            };
            let Some(before) = field.end_composition() else {
                return;
            };
            h(&mut |host| {
                if host.focused_id() != Some(id) {
                    return;
                }
                if host.is_composing() {
                    let now = field.read();
                    let text = now.since(&before).map_or("", |change| change.text);
                    host.ime(CompositionEvent::Commit(text.to_owned()));
                } else {
                    take_over(host, id, &field, &before, "");
                }
                m.show(host);
            });
            w.request_redraw();
        },
    )?;

    for (name, command) in [
        ("copy", ClipboardCommand::Copy),
        ("cut", ClipboardCommand::Cut),
        ("paste", ClipboardCommand::Paste),
    ] {
        let (m, h, w) = (mirror.clone(), host.clone(), window.clone());
        on(lifetime, root, name, move |e: ClipboardEvent| {
            let Some(data) = e.clipboard_data() else {
                return;
            };
            if m.field_of(e.target()).is_none() {
                return;
            }
            let pasting = command == ClipboardCommand::Paste;
            let brought = pasting.then(|| data.get_data("text/plain").unwrap_or_default());
            let mut clipboard = SharedClipboard::new(MemoryClipboard(brought));
            h(&mut |host| {
                host.use_clipboard(command, &clipboard);
                m.show(host);
            });
            w.request_redraw();
            if pasting {
                e.prevent_default();
            } else if let Ok(text) = clipboard.read_text()
                && data.set_data("text/plain", &text).is_ok()
            {
                e.prevent_default();
            }
        })?;
    }
    Ok(())
}
