use std::any::Any;
use std::cell::Cell;
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{LeafLifetime, Size};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct InteractionId(u64);

impl InteractionId {
    pub fn fresh() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CancelReason {
    Escape,
    CaptureLost,
    Replaced,
    Blocked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LeafPhase {
    Begin,
    Update,
    Commit,
    Cancel(CancelReason),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LeafButton {
    #[default]
    Primary,
    Secondary,
    Auxiliary,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LeafModifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LeafKey {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Enter,
    Space,
    Escape,
    Delete,
    Backspace,
    Character(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum LeafInput {
    Pointer {
        local: (f32, f32),
        button: LeafButton,
        modifiers: LeafModifiers,
    },
    Wheel {
        local: (f32, f32),
        delta: (f32, f32),
        modifiers: LeafModifiers,
    },
    Key {
        key: LeafKey,
        modifiers: LeafModifiers,
    },
    Semantic {
        action: accesskit::Action,
        data: Option<accesskit::ActionData>,
    },
}

#[derive(Clone, Copy, Debug, Default)]
struct Asked {
    capture: bool,
    prevented: bool,
}

#[derive(Clone, Debug)]
pub struct LeafEvent {
    pub occurrence: LeafLifetime,
    pub interaction: InteractionId,
    pub phase: LeafPhase,
    pub input: LeafInput,
    pub size: Size,
    asked: Rc<Cell<Asked>>,
}

impl LeafEvent {
    pub fn new(
        occurrence: LeafLifetime,
        interaction: InteractionId,
        phase: LeafPhase,
        input: LeafInput,
        size: Size,
    ) -> Self {
        Self {
            occurrence,
            interaction,
            phase,
            input,
            size,
            asked: Rc::default(),
        }
    }

    fn ask(&self, change: impl FnOnce(&mut Asked)) {
        let mut asked = self.asked.get();
        change(&mut asked);
        self.asked.set(asked);
    }

    pub fn request_capture(&self) {
        self.ask(|asked| asked.capture = true);
    }

    pub fn capture_requested(&self) -> bool {
        self.asked.get().capture
    }

    pub fn prevent_default(&self) {
        self.ask(|asked| asked.prevented = true);
    }

    pub fn default_prevented(&self) -> bool {
        self.asked.get().prevented
    }
}

#[derive(Clone)]
pub struct LeafAction {
    payload: Rc<dyn Any>,
    name: &'static str,
}

impl LeafAction {
    pub fn new<T: Any>(payload: T) -> Self {
        Self {
            payload: Rc::new(payload),
            name: std::any::type_name::<T>(),
        }
    }

    pub fn get<T: Any>(&self) -> Option<&T> {
        self.payload.downcast_ref()
    }
}

impl fmt::Debug for LeafAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("LeafAction").field(&self.name).finish()
    }
}
