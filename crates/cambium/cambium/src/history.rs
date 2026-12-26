//! What was done to the controls of a window, and what came of it. A record has kinds, counts and
//! the keys that the app gave its parts: nothing that was typed, and no name that a person reads.
use std::collections::VecDeque;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{ClipboardCommand, Modifiers, NamedKey, PointerButton};

mod steps;
mod view;
mod words;

pub use steps::TypedInto;
pub use view::{HistoryAct, HistoryWords, history_view};

/// Keeps the key of an element, and the keys of all that is in it, out of the history.
pub const PRIVATE_ATTRIBUTE: &str = "data-cambium-private";

/// Where an interaction comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    Pointer,
    Keyboard,
    /// An input method, or another text input of the platform.
    Composition,
    /// Assistive technology, through the platform.
    Assistive,
    /// The app itself, or a script that drives it.
    Script,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Press {
        button: PointerButton,
        count: u8,
    },
    /// The button was let go on what it had pressed. The press is a record of its own only if
    /// something answered it.
    Click {
        button: PointerButton,
        count: u8,
    },
    Release(PointerButton),
    /// The pointer moved while something was held, or a finger pushed a page.
    Drag {
        moves: u32,
    },
    /// It moved with nothing held. Only a detailed history has this.
    Move {
        moves: u32,
    },
    Wheel {
        turns: u32,
    },
    Cancel,
    Key {
        key: NamedKey,
        modifiers: Modifiers,
        times: u32,
    },
    /// A letter along with Ctrl, Alt or the like. Only a detailed history says which.
    Shortcut {
        modifiers: Modifiers,
        times: u32,
    },
    /// So many letters went into a field. None if the field hides them.
    Typing {
        letters: Option<u32>,
    },
    /// The same for what an input method has not finished.
    Composing {
        letters: Option<u32>,
    },
    Selecting,
    Clipboard(ClipboardCommand),
    Ask(Request),
}

/// What assistive technology or a script can ask of a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Request {
    Click,
    Focus,
    Increment,
    Decrement,
    Expand,
    Collapse,
    SetValue,
    SetText,
    ReplaceText,
    Select,
    Scroll,
    ContextMenu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Outcome {
    Handled(By),
    /// Something took it, and all is as it was.
    Unchanged,
    /// It went all its way, and nothing took it.
    Unhandled,
    /// It was stopped.
    Rejected(Stop),
    Cancelled,
}

/// What answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum By {
    View,
    /// A control that paints itself.
    Leaf,
    Producer,
    /// The app, before any control heard of it.
    App,
    ContextMenu,
    Scrollbar,
    Scrolling,
    Zoom,
    Caret,
    Focus,
}

/// Where it was stopped, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stop {
    /// Nothing is at that place, or nothing has the focus.
    NothingThere,
    /// The window has not shown what this was for.
    NotShown,
    Gone,
    Hidden,
    Disabled,
    /// An open dialog keeps it out of use.
    Behind,
    /// The control is not the one any more that was asked.
    Stale,
    /// The control has no such action.
    Unsupported,
    BadValue,
    Declined,
    LetGoElsewhere,
}

impl From<crate::Unavailable> for Stop {
    fn from(why: crate::Unavailable) -> Self {
        match why {
            crate::Unavailable::Gone => Self::Gone,
            crate::Unavailable::Hidden => Self::Hidden,
            crate::Unavailable::Behind => Self::Behind,
            crate::Unavailable::Disabled => Self::Disabled,
        }
    }
}

/// A part of the window by its role in ARIA's words and by the key that the app gave it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct PartRef {
    pub role: Option<&'static str>,
    pub key: Option<String>,
}

/// Which item of a list, or cell of a table, counted from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub item: u32,
    pub column: Option<u32>,
}

/// What it was done to. Items go by their place, since their keys can be names or addresses.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TargetRef {
    pub part: PartRef,
    /// Which item of `within` it is, or lies in.
    pub at: Option<Place>,
    /// The list or table of an item. For a part without a key, the nearest around it with one.
    pub within: Option<PartRef>,
}

/// What a record has only while a detailed history is armed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Detail {
    /// Where in the window the pointer was.
    pub at: Option<(f32, f32)>,
    /// The letter of a shortcut.
    pub letter: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InteractionRecord {
    /// Counts the records of a window, and goes on when some are gone.
    pub sequence: u64,
    /// When its first step came and when its last did, counted from when the window began.
    pub since_start: Duration,
    pub until: Duration,
    /// How long it took to answer all of them.
    pub took: Duration,
    pub route: Route,
    pub step: Step,
    pub target: Option<TargetRef>,
    pub outcome: Outcome,
    /// The first frame that was shown after it.
    pub frame: Option<u64>,
    pub detail: Option<Detail>,
}

/// How much is kept. A window keeps nothing if it is to keep no records, or for no time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct HistoryLimits {
    pub records: usize,
    /// How many letters of a key are kept. With 0 no key is.
    pub key_letters: usize,
    pub seconds: u32,
}

impl Default for HistoryLimits {
    fn default() -> Self {
        Self {
            records: 256,
            key_letters: 48,
            seconds: 600,
        }
    }
}

impl HistoryLimits {
    pub const OFF: Self = Self {
        records: 0,
        key_letters: 0,
        seconds: 0,
    };

    pub fn keeps_any(self) -> bool {
        self.records > 0 && self.seconds > 0
    }
}

/// The newest records of one window. Nothing of it is written anywhere.
#[derive(Clone, Debug, Default)]
pub struct History {
    limits: HistoryLimits,
    records: VecDeque<InteractionRecord>,
    next: u64,
    evicted: u64,
    left_out: u64,
    is_detailed: bool,
    revision: u64,
}

impl History {
    pub fn new(limits: HistoryLimits) -> Self {
        Self {
            limits,
            ..Self::default()
        }
    }

    pub fn limits(&self) -> HistoryLimits {
        self.limits
    }

    /// Keys that are too long now stay as they are until their records go.
    pub fn set_limits(&mut self, limits: HistoryLimits) {
        self.revision += u64::from(limits != self.limits);
        self.limits = limits;
        let room = if limits.keeps_any() {
            limits.records
        } else {
            0
        };
        self.make_room(room);
    }

    pub fn is_on(&self) -> bool {
        self.limits.keeps_any()
    }

    /// From the oldest to the newest.
    pub fn records(
        &self,
    ) -> impl DoubleEndedIterator<Item = &InteractionRecord> + ExactSizeIterator {
        self.records.iter()
    }

    /// How many records had to go, for room or because of their age.
    pub fn evicted(&self) -> u64 {
        self.evicted
    }

    /// How much was done that has no record: moves of a pointer that held nothing, and keys that
    /// say nothing alone.
    pub fn left_out(&self) -> u64 {
        self.left_out
    }

    /// Moves on with each change, so that who shows a copy knows when it is out of date.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn act(&mut self, act: HistoryAct) {
        match act {
            HistoryAct::Arm => self.arm(),
            HistoryAct::Disarm => self.disarm(),
            HistoryAct::Clear => self.clear(),
        }
    }

    /// Forgets all of it. The next record still counts on from the last.
    pub fn clear(&mut self) {
        self.revision += 1;
        self.records.clear();
        self.evicted = 0;
        self.left_out = 0;
    }

    /// Keeps more from now on: where the pointer is, its every move, and the letters of
    /// shortcuts. Never what is typed. Every window begins without.
    pub fn arm(&mut self) {
        self.revision += u64::from(!self.is_detailed);
        self.is_detailed = true;
    }

    /// The details that are there stay until their records go.
    pub fn disarm(&mut self) {
        self.revision += u64::from(self.is_detailed);
        self.is_detailed = false;
    }

    pub fn is_armed(&self) -> bool {
        self.is_detailed
    }

    pub fn leave_out(&mut self) {
        if self.is_on() {
            self.left_out = self.left_out.saturating_add(1);
        }
    }

    /// Adds a record, or lets the last one go on with it. Its number is given here.
    pub fn record(&mut self, mut record: InteractionRecord) {
        if !self.is_on() {
            return;
        }
        self.revision += 1;
        self.expire(record.until);
        if let Some(last) = self.records.back_mut() {
            record = match last.go_on_with(record) {
                Ok(()) => return,
                Err(record) => *record,
            };
        }
        self.make_room(self.limits.records - 1);
        record.sequence = self.next;
        self.next += 1;
        self.records.push_back(record);
    }

    /// Lets go of what is too old by now.
    pub fn expire(&mut self, now: Duration) {
        let age = Duration::from_secs(self.limits.seconds.into());
        while let Some(first) = self.records.front()
            && first.until + age < now
        {
            self.evict();
        }
    }

    /// A frame is on screen, the first after the records that have none yet.
    pub fn presented(&mut self, frame: u64) {
        let waiting = self.records.iter_mut().rev();
        for record in waiting.take_while(|record| record.frame.is_none()) {
            record.frame = Some(frame);
            self.revision += 1;
        }
    }

    fn make_room(&mut self, room: usize) {
        while self.records.len() > room {
            self.evict();
        }
    }

    fn evict(&mut self) {
        self.records.pop_front();
        self.evicted = self.evicted.saturating_add(1);
        self.revision += 1;
    }
}

impl Outcome {
    /// Which of two says more about what came of a step.
    fn weight(self) -> u8 {
        match self {
            Self::Unhandled => 0,
            Self::Rejected(_) => 1,
            Self::Cancelled => 2,
            Self::Unchanged => 3,
            Self::Handled(By::Focus) => 4,
            Self::Handled(By::Caret) => 5,
            Self::Handled(_) => 6,
        }
    }

    /// The one of two that says more, the first if both say the same.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        if other.weight() > self.weight() {
            other
        } else {
            self
        }
    }

    /// Whether nothing answered but the focus and the caret.
    fn is_slight(self) -> bool {
        self.weight() <= Self::Handled(By::Caret).weight() && self != Self::Cancelled
    }
}

impl InteractionRecord {
    pub fn new(at: Duration, route: Route, step: Step) -> Self {
        Self {
            sequence: 0,
            since_start: at,
            until: at,
            took: Duration::ZERO,
            route,
            step,
            target: None,
            outcome: Outcome::Unhandled,
            frame: None,
            detail: None,
        }
    }

    /// Takes in the next record if it only goes on with this one, or gives it back.
    fn go_on_with(&mut self, next: Self) -> Result<(), Box<Self>> {
        let letter = |detail: &Option<Detail>| detail.as_ref().and_then(|of| of.letter.clone());
        let same = self.route == next.route
            && self.target == next.target
            && letter(&self.detail) == letter(&next.detail);
        let hides = self.step.hides() && next.step.hides();
        let goes_on = match next.step {
            // A press that did something is told apart from its click.
            Step::Click { .. } => self.outcome.is_slight(),
            _ => self.outcome == next.outcome || hides,
        };
        let step = self.step.then(next.step).filter(|_| same && goes_on);
        let Some(step) = step else {
            return Err(Box::new(next));
        };
        self.step = step;
        self.outcome = next.outcome.or(self.outcome);
        // How long it took would tell how much was typed.
        if !hides {
            self.until = next.until;
            self.took += next.took;
        }
        self.frame = None;
        if next.detail.is_some() {
            self.detail = next.detail;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
