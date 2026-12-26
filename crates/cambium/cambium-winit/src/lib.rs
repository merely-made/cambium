pub mod preferences;
pub mod scroll;

pub use scroll::{ScrollbarFade, wheel_axes};

use cambium::{CompositionEvent, Key, KeyEvent, Modifiers, NamedKey};
use winit::event::Ime;
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey as WinitNamedKey};

pub fn key_event_from_winit(key: &WinitKey, mods: Modifiers) -> Option<KeyEvent> {
    let mapped = match key {
        WinitKey::Character(s) if s.as_str() == " " => Key::Named(NamedKey::Space),
        WinitKey::Character(s) => Key::Character(s.to_string()),
        WinitKey::Named(named) => Key::Named(match named {
            WinitNamedKey::Backspace => NamedKey::Backspace,
            WinitNamedKey::Enter => NamedKey::Enter,
            WinitNamedKey::Tab => NamedKey::Tab,
            WinitNamedKey::Escape => NamedKey::Escape,
            WinitNamedKey::ArrowLeft => NamedKey::ArrowLeft,
            WinitNamedKey::ArrowRight => NamedKey::ArrowRight,
            WinitNamedKey::ArrowUp => NamedKey::ArrowUp,
            WinitNamedKey::ArrowDown => NamedKey::ArrowDown,
            WinitNamedKey::Delete => NamedKey::Delete,
            WinitNamedKey::Insert => NamedKey::Insert,
            WinitNamedKey::Home => NamedKey::Home,
            WinitNamedKey::End => NamedKey::End,
            WinitNamedKey::F2 => NamedKey::F2,
            WinitNamedKey::F10 => NamedKey::F10,
            WinitNamedKey::ContextMenu => NamedKey::ContextMenu,
            WinitNamedKey::Alt => NamedKey::Alt,
            WinitNamedKey::PageUp => NamedKey::PageUp,
            WinitNamedKey::PageDown => NamedKey::PageDown,
            _ => NamedKey::Other,
        }),
        WinitKey::Dead(_) | WinitKey::Unidentified(_) => return None,
    };
    Some(KeyEvent::with_mods(mapped, mods))
}

pub fn modifiers_from_winit(state: ModifiersState) -> Modifiers {
    Modifiers {
        shift: state.shift_key(),
        ctrl: state.control_key(),
        alt: state.alt_key(),
        meta: state.meta_key(),
    }
}

pub fn composition_from_winit(ime: &Ime) -> Option<CompositionEvent> {
    Some(match ime {
        Ime::Enabled => CompositionEvent::Enabled,
        Ime::Preedit(text, selection) => CompositionEvent::Preedit {
            text: text.clone(),
            selection: *selection,
        },
        Ime::Commit(text) => CompositionEvent::Commit(text.clone()),
        Ime::Disabled => CompositionEvent::Disabled,
        _ => return None,
    })
}

pub fn ime_event_from_winit(ime: &Ime) -> Option<KeyEvent> {
    composition_from_winit(ime).map(|event| KeyEvent::new(Key::Composition(event)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_key_preserves_modifiers() {
        let mods = Modifiers {
            shift: true,
            ctrl: false,
            alt: false,
            meta: false,
        };
        let event = key_event_from_winit(&WinitKey::Character("A".into()), mods)
            .expect("a character key should map");

        assert!(matches!(event.key, Key::Character(ref value) if value == "A"));
        assert_eq!(event.mods, mods);
    }

    #[test]
    fn named_and_unidentified_keys_use_explicit_fallbacks() {
        let enter =
            key_event_from_winit(&WinitKey::Named(WinitNamedKey::Enter), Modifiers::default())
                .expect("Enter should map");
        assert!(matches!(enter.key, Key::Named(NamedKey::Enter)));

        let f10 = key_event_from_winit(&WinitKey::Named(WinitNamedKey::F10), Modifiers::default())
            .expect("F10 should map for menubar entry");
        assert!(matches!(f10.key, Key::Named(NamedKey::F10)));
        let alt = key_event_from_winit(&WinitKey::Named(WinitNamedKey::Alt), Modifiers::default())
            .expect("Alt should map for menubar entry");
        assert!(matches!(alt.key, Key::Named(NamedKey::Alt)));

        assert!(
            key_event_from_winit(
                &WinitKey::Unidentified(winit::keyboard::NativeKey::Unidentified),
                Modifiers::default(),
            )
            .is_none()
        );
    }

    #[test]
    fn ime_preedit_and_commit_preserve_platform_payloads() {
        let preedit = ime_event_from_winit(&Ime::Preedit("かな".to_owned(), Some((3, 6))));
        assert!(matches!(
            preedit.unwrap().key,
            Key::Composition(CompositionEvent::Preedit {
                ref text,
                selection: Some((3, 6)),
            }) if text == "かな"
        ));

        let commit = ime_event_from_winit(&Ime::Commit("仮名".to_owned()));
        assert!(matches!(
            commit.unwrap().key,
            Key::Composition(CompositionEvent::Commit(ref text)) if text == "仮名"
        ));
    }
}
