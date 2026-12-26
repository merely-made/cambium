//! Short messages that come up over the page and go again by themselves.
use std::time::Duration;

use meristem::AnyView;

use crate::{
    BESIDE_MODAL_ATTRIBUTE, Elapsed, ElementView, FocusScope, FocusWithin, GenetCtx, GenetElement,
    HoverEvent, HoverPhase, Key, KeyEvent, Keyed, NamedKey, StatusSeverity, button, el,
    focus_scope, on_elapsed, on_focus_within, on_hover, on_key, part, request_focus, with_ids,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub key: String,
    /// Says all of it. The colour that goes with the severity does not reach everyone.
    pub text: String,
    pub severity: StatusSeverity,
    /// What a button in it offers, such as "Undo".
    pub action: Option<String>,
    /// It goes only when a person closes it.
    pub stays: bool,
}

impl Notice {
    pub fn new(key: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            text: text.into(),
            severity: StatusSeverity::default(),
            action: None,
            stays: false,
        }
    }

    /// One about something that was refused stays.
    #[must_use]
    pub fn with_severity(mut self, severity: StatusSeverity) -> Self {
        self.stays |= severity == StatusSeverity::Refused;
        self.severity = severity;
        self
    }

    /// One that offers something stays, since not everyone gets there in time.
    #[must_use]
    pub fn with_action(mut self, label: impl Into<String>) -> Self {
        self.stays = true;
        self.action = Some(label.into());
        self
    }

    #[must_use]
    pub fn staying(mut self, stays: bool) -> Self {
        self.stays = stays;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoticeWords {
    /// What all of them together are called.
    pub region: String,
    pub close: String,
}

impl Default for NoticeWords {
    fn default() -> Self {
        Self {
            region: "Notifications".into(),
            close: "Close".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoticeEvent {
    /// A person took what the notice with this key offers.
    Act(String),
    /// It is gone, by itself or because a person closed it.
    Closed(String),
}

impl crate::Action for NoticeEvent {}

#[derive(Clone, Debug)]
struct Entry {
    notice: Notice,
    serial: u64,
}

#[derive(Clone, Debug)]
pub struct Notices {
    /// How long one shows. With `None` each stays until a person closes it. This belongs among the
    /// settings of an app, since people read at different speeds.
    pub time: Option<Duration>,
    /// How many show together. The others wait.
    pub at_once: usize,
    pub words: NoticeWords,
    all: Vec<Entry>,
    last: u64,
    /// The pointer is on one. None goes away by itself then, nor while one has the focus.
    pointed: bool,
    focused: Option<u64>,
    /// Gets the focus, since the one that had it was closed.
    next: Option<u64>,
}

impl Default for Notices {
    fn default() -> Self {
        Self {
            time: Some(Duration::from_secs(8)),
            at_once: 3,
            words: NoticeWords::default(),
            all: Vec::new(),
            last: 0,
            pointed: false,
            focused: None,
            next: None,
        }
    }
}

impl Notices {
    /// Shows a notice, in the place of the one with the same key if there is one.
    pub fn show(&mut self, notice: Notice) {
        self.last += 1;
        let entry = Entry {
            notice,
            serial: self.last,
        };
        let key = &entry.notice.key;
        let Some(there) = self.all.iter_mut().find(|there| there.notice.key == *key) else {
            self.all.push(entry);
            return;
        };
        if self.focused == Some(there.serial) {
            self.next = Some(entry.serial);
        }
        *there = entry;
    }

    /// Those that show, and then those that wait.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Notice> {
        self.all.iter().map(|entry| &entry.notice)
    }

    pub fn close(&mut self, key: &str) {
        if let Some(at) = self.all.iter().position(|entry| entry.notice.key == key) {
            self.close_at(at);
        }
    }

    fn close_at(&mut self, at: usize) -> Notice {
        let entry = self.all.remove(at);
        if self.focused == Some(entry.serial) {
            self.focused = None;
            let beside = self.all.get(at).or(self.all.last());
            self.next = beside.map(|entry| entry.serial);
        }
        self.pointed &= !self.all.is_empty();
        entry.notice
    }

    fn done(&mut self, serial: u64, acts: bool) -> Option<NoticeEvent> {
        let at = self.all.iter().position(|entry| entry.serial == serial)?;
        let key = self.close_at(at).key;
        Some(match acts {
            true => NoticeEvent::Act(key),
            false => NoticeEvent::Closed(key),
        })
    }

    fn shown(&self) -> &[Entry] {
        &self.all[..self.all.len().min(self.at_once.max(1))]
    }

    fn time_for(&self, notice: &Notice) -> Option<Duration> {
        let held = self.pointed || self.focused.is_some();
        self.time.filter(|_| !held && !notice.stays)
    }

    fn view_of(&self, entry: &Entry) -> NoticeView {
        let (notice, serial) = (&entry.notice, entry.serial);
        let mut text = el::<_, Self, NoticeEvent>("div", notice.text.clone())
            .attr("class", "notice-text")
            .attr("id", part("text"));
        if notice.severity == StatusSeverity::Refused {
            text = text.attr("role", "alert");
        }
        let act = notice.action.clone().map(|label| {
            button(label, move |notices: &mut Self, _| {
                notices.done(serial, true)
            })
            .attr("class", "notice-action")
            .attr("aria-describedby", part("text"))
        });
        let close = button("\u{00d7}", move |notices: &mut Self, _| {
            notices.done(serial, false)
        })
        .attr("class", "notice-close")
        .attr("aria-label", self.words.close.clone())
        .attr("aria-describedby", part("text"));
        let close = request_focus(close, self.next == Some(serial));
        // Only the text is to be spoken when the notice comes.
        let buttons = el("div", (act, close))
            .attr("class", "notice-buttons")
            .attr("aria-live", "off");
        let view = el("div", (text, buttons))
            .attr("class", "notice")
            .attr("data-severity", notice.severity.token());
        let view = on_key(view, move |notices: &mut Self, event: KeyEvent| {
            let closes = matches!(event.key, Key::Named(NamedKey::Escape));
            closes.then(|| {
                event.prevent_default();
                event.stop_propagation();
                notices.done(serial, false)
            })?
        });
        let view = on_focus_within(
            view.focusable(false),
            move |notices: &mut Self, focus: FocusWithin| {
                if focus.within {
                    (notices.focused, notices.next) = (Some(serial), None);
                } else if notices.focused == Some(serial) {
                    notices.focused = None;
                }
            },
        );
        let view = on_elapsed(
            view,
            self.time_for(notice),
            move |notices: &mut Self, _: Elapsed| notices.done(serial, false),
        );
        Box::new(with_ids(view))
    }
}

type NoticeView = Box<dyn AnyView<Notices, NoticeEvent, GenetCtx, GenetElement>>;

/// The notices that show now. An app keeps this in its window at any time, also while there are
/// none, since screen readers only speak what comes into a part of the page that they know.
pub fn notices(state: &Notices) -> impl ElementView<Notices, NoticeEvent> + use<> {
    let shown = state.shown();
    let views = shown
        .iter()
        .map(|entry| (entry.serial, state.view_of(entry)));
    let mut region = el::<_, Notices, NoticeEvent>("div", views.collect::<Keyed<_, _>>())
        .attr("class", "notices")
        .attr("aria-live", "polite")
        .attr(BESIDE_MODAL_ATTRIBUTE, "any");
    if !shown.is_empty() {
        region = region
            .attr("role", "region")
            .attr("aria-label", state.words.region.clone());
    }
    let region = on_hover(
        region,
        |notices: &mut Notices, hover: HoverEvent| match hover.phase {
            HoverPhase::Enter => notices.pointed = true,
            HoverPhase::Leave => notices.pointed = false,
            HoverPhase::Move => hover.defer_rebuild(),
        },
    );
    // With the last of them the focus goes back to where it was.
    let scope = (!shown.is_empty()).then(FocusScope::returning);
    focus_scope(region, scope)
}

#[cfg(test)]
mod tests;
