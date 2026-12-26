#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Character(String),
    Named(NamedKey),
    Unidentified,
    Dead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedKey {
    Backspace,
    Enter,
    Tab,
    Escape,
    Space,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Delete,
    Home,
    End,
    F2,
    F10,
    ContextMenu,
    Alt,
    PageUp,
    PageDown,
    Insert,
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyPress {
    pub key: Key,
    pub text: Option<String>,
    pub modifiers: Modifiers,
    pub repeat: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box2 {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Modifiers {
    pub const NONE: Self = Self {
        shift: false,
        ctrl: false,
        alt: false,
        meta: false,
    };

    pub fn is_command_chord(self) -> bool {
        self.ctrl || self.meta
    }
}

impl KeyPress {
    pub fn new(key: Key) -> Self {
        let text = match &key {
            Key::Character(c) => Some(c.clone()),
            _ => None,
        };
        Self {
            key,
            text,
            modifiers: Modifiers::NONE,
            repeat: false,
        }
    }

    pub fn named(named: NamedKey) -> Self {
        Self::new(Key::Named(named))
    }

    pub fn character(text: impl Into<String>) -> Self {
        Self::new(Key::Character(text.into()))
    }

    #[must_use]
    pub fn with_modifiers(mut self, modifiers: Modifiers) -> Self {
        self.modifiers = modifiers;
        self
    }

    #[must_use]
    pub fn repeated(mut self) -> Self {
        self.repeat = true;
        self
    }

    /// On a layout without Latin letters, a shortcut goes by the letter that a Latin keyboard
    /// has in the same place.
    #[must_use]
    pub fn with_letter_at(mut self, letter: Option<char>) -> Self {
        let Modifiers { shift, alt, .. } = self.modifiers;
        if let (Key::Character(typed), Some(letter)) = (&self.key, letter)
            && !typed.is_ascii()
            && !alt
            && self.modifiers.is_command_chord()
        {
            let letter = if shift {
                letter.to_ascii_uppercase()
            } else {
                letter
            };
            self.key = Key::Character(letter.into());
        }
        self
    }

    pub fn opens_context_menu(&self) -> bool {
        match self.key {
            Key::Named(NamedKey::ContextMenu) => true,
            Key::Named(NamedKey::F10) => {
                self.modifiers.shift && !self.modifiers.alt && !self.modifiers.is_command_chord()
            },
            _ => false,
        }
    }

    pub fn injected_text(&self) -> Option<&str> {
        if !matches!(self.key, Key::Unidentified) {
            return None;
        }
        if self.modifiers.is_command_chord() {
            return None;
        }
        let text = self.text.as_deref()?;
        if text.is_empty() || text.chars().any(char::is_control) {
            return None;
        }
        Some(text)
    }

    pub fn to_runner_key(&self) -> Option<cambium::KeyEvent> {
        let mods = self.modifiers.into();
        let mapped = match &self.key {
            Key::Character(s) => cambium::Key::Character(s.clone()),
            Key::Named(named) => cambium::Key::Named((*named).into()),
            Key::Unidentified => cambium::Key::Character(self.injected_text()?.to_string()),
            Key::Dead => return None,
        };
        Some(cambium::KeyEvent::with_mods(mapped, mods).with_time(key_time()))
    }

    pub fn direction(&self) -> Option<Direction> {
        match &self.key {
            Key::Named(named) => Direction::from_named(*named),
            _ => None,
        }
    }
}

/// When a key is pressed, counted from the first one.
pub(crate) fn key_time() -> crate::Duration {
    static FIRST: std::sync::OnceLock<crate::Instant> = std::sync::OnceLock::new();
    FIRST.get_or_init(crate::Instant::now).elapsed()
}

impl Direction {
    pub fn from_named(named: NamedKey) -> Option<Self> {
        Some(match named {
            NamedKey::ArrowUp => Self::Up,
            NamedKey::ArrowDown => Self::Down,
            NamedKey::ArrowLeft => Self::Left,
            NamedKey::ArrowRight => Self::Right,
            _ => return None,
        })
    }
}

impl Box2 {
    pub fn centre(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

impl From<NamedKey> for cambium::NamedKey {
    fn from(named: NamedKey) -> Self {
        match named {
            NamedKey::Backspace => Self::Backspace,
            NamedKey::Enter => Self::Enter,
            NamedKey::Tab => Self::Tab,
            NamedKey::Escape => Self::Escape,
            NamedKey::Space => Self::Space,
            NamedKey::ArrowLeft => Self::ArrowLeft,
            NamedKey::ArrowRight => Self::ArrowRight,
            NamedKey::ArrowUp => Self::ArrowUp,
            NamedKey::ArrowDown => Self::ArrowDown,
            NamedKey::Delete => Self::Delete,
            NamedKey::Home => Self::Home,
            NamedKey::End => Self::End,
            NamedKey::F2 => Self::F2,
            NamedKey::F10 => Self::F10,
            NamedKey::ContextMenu => Self::ContextMenu,
            NamedKey::Alt => Self::Alt,
            NamedKey::PageUp => Self::PageUp,
            NamedKey::PageDown => Self::PageDown,
            NamedKey::Insert => Self::Insert,
            NamedKey::Other => Self::Other,
        }
    }
}

impl From<Modifiers> for cambium::Modifiers {
    fn from(mods: Modifiers) -> Self {
        Self {
            shift: mods.shift,
            ctrl: mods.ctrl,
            alt: mods.alt,
            meta: mods.meta,
        }
    }
}
