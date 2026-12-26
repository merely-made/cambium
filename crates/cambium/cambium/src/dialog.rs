//! A window inside the window. Nothing behind it can be used until it is answered or closed.
use meristem::ViewSequence;

use crate::optional_action::Maybe;
use crate::{
    BESIDE_MODAL_ATTRIBUTE, ElementView, FocusScope, GenetCtx, GenetElement, InitialFocus,
    OptionalAction, OverlayDismiss, PointerClick, button, el, focus_scope, on_click, on_dismiss,
    part, request_focus, with_ids,
};

/// What closes a dialog without an answer, as `closedby` has it in HTML.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClosedBy {
    /// Escape, or a press outside.
    Any,
    /// Escape.
    #[default]
    Request,
    /// Only an answer.
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnswerKind {
    #[default]
    Plain,
    /// What most people came for.
    Main,
    /// It takes something away for good. The focus never starts on it.
    Destructive,
    /// Everything stays as it is.
    Cancel,
}

impl AnswerKind {
    pub fn token(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Main => "main",
            Self::Destructive => "destructive",
            Self::Cancel => "cancel",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogAnswer {
    pub key: String,
    pub label: String,
    pub kind: AnswerKind,
    pub disabled: bool,
}

impl DialogAnswer {
    pub fn new(key: impl Into<String>, label: impl Into<String>, kind: AnswerKind) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind,
            disabled: false,
        }
    }

    #[must_use]
    pub fn disabled(self, disabled: bool) -> Self {
        Self { disabled, ..self }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dialog {
    pub title: String,
    /// What it is about. Screen readers speak it when the dialog opens.
    pub message: Option<String>,
    /// It interrupts with something that has to be known or decided now.
    pub alert: bool,
    pub closed_by: ClosedBy,
    pub answers: Vec<DialogAnswer>,
}

impl Dialog {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    pub fn alert(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            alert: true,
            message: Some(message.into()),
            ..Self::new(title)
        }
    }

    #[must_use]
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    #[must_use]
    pub fn with_answers(mut self, answers: impl IntoIterator<Item = DialogAnswer>) -> Self {
        self.answers = answers.into_iter().collect();
        self
    }

    #[must_use]
    pub fn closed_by(mut self, closed_by: ClosedBy) -> Self {
        self.closed_by = closed_by;
        self
    }

    /// Whether a hasty Enter could do harm. The focus starts on the safest answer then.
    fn is_careful(&self) -> bool {
        let mut answers = self.answers.iter();
        self.alert || answers.any(|answer| answer.kind == AnswerKind::Destructive)
    }

    fn safest(&self) -> Option<usize> {
        let first = |wanted: fn(AnswerKind) -> bool| {
            let mut answers = self.answers.iter();
            answers.position(|answer| wanted(answer.kind) && !answer.disabled)
        };
        first(|kind| kind == AnswerKind::Cancel)
            .or_else(|| first(|kind| kind != AnswerKind::Destructive))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogEvent {
    /// The key of an answer.
    Answer(String),
    Close(OverlayDismiss),
}

/// An open dialog. An app has it in its view while the dialog is open, and the focus goes back to
/// where it was when the dialog is gone. It starts on the first thing in `content` that takes it,
/// on what asks for it with [`request_focus`], or on the safest answer if one is destructive.
pub fn dialog<State, Action, Content, OA, F>(
    dialog: &Dialog,
    content: Content,
    handler: F,
) -> impl ElementView<State, Action> + use<State, Action, Content, OA, F>
where
    State: 'static,
    Action: 'static,
    Content: ViewSequence<State, Action, GenetCtx, GenetElement>,
    OA: OptionalAction<Action> + 'static,
    F: Fn(&mut State, DialogEvent) -> OA + Clone + 'static,
{
    let careful = dialog.is_careful();
    let safest = dialog.safest().filter(|_| careful);
    let answers: Vec<_> = dialog
        .answers
        .iter()
        .enumerate()
        .map(|(index, answer)| {
            let (key, handler) = (answer.key.clone(), handler.clone());
            let answer = button(answer.label.clone(), move |state: &mut State, _| {
                handler(state, DialogEvent::Answer(key.clone()))
            })
            .attr("class", "dialog-answer")
            .attr("data-kind", answer.kind.token())
            .disabled(answer.disabled);
            request_focus(answer, safest == Some(index))
        })
        .collect();
    let answers = (!answers.is_empty())
        .then(|| el::<_, State, Action>("div", answers).attr("class", "dialog-answers"));

    let title = el::<_, State, Action>("h2", dialog.title.clone())
        .attr("class", "dialog-title")
        .attr("id", part("title"));
    let message = dialog.message.clone().map(|message| {
        el::<_, State, Action>("p", message)
            .attr("class", "dialog-message")
            .attr("id", part("message"))
    });
    let mut panel = el::<_, State, Action>("div", (title, message, content, answers))
        .attr("class", "dialog")
        .attr(
            "role",
            if dialog.alert {
                "alertdialog"
            } else {
                "dialog"
            },
        )
        .attr("aria-modal", "true")
        .attr("aria-labelledby", part("title"));
    if dialog.message.is_some() {
        panel = panel.attr("aria-describedby", part("message"));
    }
    let scope = FocusScope::modal().with_initial(match careful && safest.is_none() {
        true => InitialFocus::Container,
        false => InitialFocus::First,
    });
    let (escape, outside) = (handler.clone(), handler);
    let panel = on_dismiss(
        focus_scope(panel, scope),
        move |state: &mut State, reason| escape(state, DialogEvent::Close(reason)),
    )
    .enabled(dialog.closed_by != ClosedBy::None);

    let closes = dialog.closed_by == ClosedBy::Any;
    over_window(panel, move |state: &mut State| {
        let close = DialogEvent::Close(OverlayDismiss::OutsideClick);
        Maybe(closes.then(|| outside(state, close)))
    })
}

/// Lays a panel over the window. A press beside it goes to `outside` and to nothing behind it.
pub(crate) fn over_window<State, Action, Panel, OA, F>(
    panel: Panel,
    outside: F,
) -> impl ElementView<State, Action> + use<State, Action, Panel, OA, F>
where
    State: 'static,
    Action: 'static,
    Panel: ElementView<State, Action>,
    OA: OptionalAction<Action> + 'static,
    F: Fn(&mut State) -> OA + 'static,
{
    let backdrop = el::<_, State, Action>("div", ())
        .attr("class", "dialog-backdrop")
        .attr("aria-hidden", "true");
    let backdrop = on_click(backdrop, move |state: &mut State, _: PointerClick| {
        outside(state)
    });
    with_ids(
        el::<_, State, Action>("div", (backdrop, panel))
            .attr("class", "dialog-layer")
            .attr(BESIDE_MODAL_ATTRIBUTE, "group"),
    )
}

#[cfg(test)]
#[path = "dialog_tests.rs"]
mod tests;
