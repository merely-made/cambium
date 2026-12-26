use cambium::CompositionEvent;
use cambium_rootstock::{Key, KeyPress, Modifiers, NamedKey};
use web_sys::{KeyboardEvent, WheelEvent};

fn named_from_dom(key: &str) -> Option<NamedKey> {
    Some(match key {
        "Backspace" => NamedKey::Backspace,
        "Enter" => NamedKey::Enter,
        "Tab" => NamedKey::Tab,
        "Escape" => NamedKey::Escape,
        " " | "Spacebar" => NamedKey::Space,
        "ArrowLeft" | "Left" => NamedKey::ArrowLeft,
        "ArrowRight" | "Right" => NamedKey::ArrowRight,
        "ArrowUp" | "Up" => NamedKey::ArrowUp,
        "ArrowDown" | "Down" => NamedKey::ArrowDown,
        "Delete" | "Del" => NamedKey::Delete,
        "Home" => NamedKey::Home,
        "End" => NamedKey::End,
        "PageUp" => NamedKey::PageUp,
        "PageDown" => NamedKey::PageDown,
        "Insert" => NamedKey::Insert,
        "F2" => NamedKey::F2,
        "F10" => NamedKey::F10,
        "ContextMenu" => NamedKey::ContextMenu,
        _ => return None,
    })
}

pub fn modifiers_from_dom(event: &KeyboardEvent) -> Modifiers {
    Modifiers {
        shift: event.shift_key(),
        ctrl: event.ctrl_key(),
        alt: event.alt_key(),
        meta: event.meta_key(),
    }
}

pub fn key_press_from_dom(event: &KeyboardEvent) -> KeyPress {
    let dom_key = event.key();
    let key = match dom_key.as_str() {
        "Dead" => Key::Dead,
        "Unidentified" => Key::Unidentified,
        other => match named_from_dom(other) {
            Some(named) => Key::Named(named),
            None if other.chars().count() == 1 => Key::Character(other.to_string()),
            None => Key::Named(NamedKey::Other),
        },
    };
    let text = match &key {
        Key::Character(c) => Some(c.clone()),
        Key::Unidentified => Some(dom_key.clone()).filter(|k| k != "Unidentified"),
        _ => None,
    };
    KeyPress {
        key,
        text,
        modifiers: modifiers_from_dom(event),
        repeat: event.repeat(),
    }
    .with_letter_at(letter_at(&event.code()))
}

fn letter_at(place: &str) -> Option<char> {
    let letter = place.strip_prefix("Key")?.chars().next()?;
    Some(letter.to_ascii_lowercase())
}

pub fn wheel_delta_from_dom(event: &WheelEvent, line_px: f32, page_px: f32) -> (f32, f32) {
    super::wheel_delta_pixels(
        event.delta_x(),
        event.delta_y(),
        event.delta_mode(),
        line_px,
        page_px,
    )
}

pub fn composition_from_dom(kind: CompositionKind, data: String) -> CompositionEvent {
    match kind {
        CompositionKind::Start => CompositionEvent::Enabled,
        CompositionKind::Update => CompositionEvent::Preedit {
            text: data,
            selection: None,
        },
        CompositionKind::End => CompositionEvent::Commit(data),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompositionKind {
    Start,
    Update,
    End,
}
