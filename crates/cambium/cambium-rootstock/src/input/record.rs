//! Tells the history of a window what was done to it, and what came of that.
use std::sync::OnceLock;

use cambium::history::{Detail, History, InteractionRecord, Request, TypedInto};
use cambium::{DispatchOutcome, KeyEvent};

use super::*;
use crate::{
    A11yAction, A11yDispatch, A11yRejection, A11yRequest, A11yTarget, HostTree, Instant,
    ScrollTarget, WindowDom,
};

mod target;

/// The record of what is being answered now.
pub(crate) struct Draft {
    record: InteractionRecord,
    began: Instant,
}

/// Whether each thing that is done goes to stderr too, as a line that tells no more than its
/// record.
fn is_traced() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asks = |name| std::env::var(name).is_ok_and(|value| !value.is_empty() && value != "0");
        asks("CAMBIUM_HOST_KEY_TRACE") || asks("CAMBIUM_HOST_PERF_TRACE")
    })
}

/// What a key does, and the letter that only a detailed history keeps.
fn step_of(event: Option<&KeyEvent>, into: TypedInto) -> (Step, Option<Detail>) {
    let step = event.and_then(|event| Step::of_key(event, into));
    let letter = event.and_then(|event| Step::letter_of(event, into));
    (
        step.unwrap_or(Step::Key {
            key: cambium::NamedKey::Other,
            modifiers: Default::default(),
            times: 1,
        }),
        letter.map(|letter| Detail {
            letter: Some(letter),
            ..Detail::default()
        }),
    )
}

/// What the last dispatch came to, which went to `node`.
fn outcome_of<State>(runner: &impl HostTree<State>, node: NodeId, by: By) -> Outcome {
    match runner.outcome() {
        DispatchOutcome::Handled => Outcome::Handled(by),
        DispatchOutcome::Unchanged => Outcome::Unchanged,
        DispatchOutcome::Unhandled => Outcome::Unhandled,
        DispatchOutcome::Refused => {
            Outcome::Rejected(runner.unavailable(node).map_or(Stop::Declined, Stop::from))
        },
    }
}

fn asked_for(action: &A11yAction) -> Request {
    match action {
        A11yAction::Click => Request::Click,
        A11yAction::Focus => Request::Focus,
        A11yAction::Increment => Request::Increment,
        A11yAction::Decrement => Request::Decrement,
        A11yAction::Expand => Request::Expand,
        A11yAction::Collapse => Request::Collapse,
        A11yAction::SetValue(_) => Request::SetValue,
        A11yAction::SetText(_) => Request::SetText,
        A11yAction::ReplaceSelectedText(_) => Request::ReplaceText,
        A11yAction::SetTextSelection(_) => Request::Select,
        A11yAction::ScrollIntoView(_) | A11yAction::ScrollTextIntoView { .. } => Request::Scroll,
        A11yAction::ShowContextMenu => Request::ContextMenu,
    }
}

fn answered_by(request: &A11yRequest) -> By {
    match (&request.target, asked_for(&request.action)) {
        (_, Request::Focus) => By::Focus,
        (_, Request::Scroll) => By::Scrolling,
        (_, Request::ContextMenu) => By::ContextMenu,
        (A11yTarget::Produced(_), _) => By::Producer,
        (A11yTarget::Node(_), _) => By::View,
    }
}

/// `why` is what keeps the control from being used, if the document knows of anything.
fn stop_of(refused: A11yRejection, node: Option<NodeId>, why: Option<Stop>) -> Outcome {
    Outcome::Rejected(match refused {
        A11yRejection::Cancelled => return Outcome::Cancelled,
        A11yRejection::Unavailable => why.unwrap_or(Stop::NotShown),
        A11yRejection::TargetAbsent => why.unwrap_or(if node.is_some() {
            Stop::Hidden
        } else {
            Stop::Gone
        }),
        A11yRejection::StaleTarget => Stop::Stale,
        A11yRejection::Disabled => Stop::Disabled,
        A11yRejection::Unsupported => Stop::Unsupported,
        A11yRejection::InvalidValue => Stop::BadValue,
    })
}

impl Draft {
    /// None if nobody is to know of it.
    fn begin(history: &mut History, since: Instant, route: Route, step: Step) -> Option<Self> {
        let is_kept = history.is_armed() || !matches!(step, Step::Move { .. });
        if !(is_kept && history.is_on() || is_traced()) {
            history.leave_out();
            return None;
        }
        let began = Instant::now();
        Some(Self {
            record: InteractionRecord::new(began.duration_since(since), route, step),
            began,
        })
    }

    fn aim<State>(&mut self, runner: &impl HostTree<State>, history: &History, node: NodeId) {
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = WindowDom::new(&dom, runner.mount());
        if view.contains(node) {
            let letters = history.limits().key_letters;
            self.record.target = Some(target::describe(&view, node, letters));
        }
    }

    fn note(&mut self, outcome: Outcome) {
        self.record.outcome = self.record.outcome.or(outcome);
    }

    /// Said here because a caret moves while the runner is still in use.
    pub(super) fn moved_caret(&mut self) {
        self.note(Outcome::Handled(By::Caret));
    }

    fn finish(self, history: &mut History, pointer: (f32, f32)) {
        let mut record = self.record;
        record.took = self.began.elapsed();
        if is_traced() {
            let millis = |time: crate::Duration| time.as_secs_f64() * 1_000.0;
            let (at, took) = (millis(record.since_start), millis(record.took));
            eprintln!("[cambium-host] input at={at:.1}ms took={took:.2}ms {record}");
        }
        let is_kept = match record.step {
            Step::Move { .. } => history.is_armed(),
            Step::Key {
                key: cambium::NamedKey::Other,
                ..
            } => matches!(record.outcome, Outcome::Handled(_)),
            _ => true,
        };
        if !is_kept {
            history.leave_out();
            return;
        }
        if !history.is_armed() {
            record.detail = None;
        } else if record.step.is_by_pointer() {
            record.detail.get_or_insert_default().at = Some(pointer);
        }
        history.record(record);
    }
}

/// A key that the app or a script sends to the focus by way of `AppCtx`.
pub(crate) fn record_sent_key<State, T: HostTree<State>>(
    runner: &mut T,
    history: &mut History,
    since: Instant,
    event: KeyEvent,
) {
    let (step, letter) = step_of(Some(&event), focused_text::typed_into(runner));
    let mut draft = Draft::begin(history, since, Route::Script, step);
    let before = runner.focus();
    if let Some(draft) = draft.as_mut() {
        draft.record.detail = letter;
        match before {
            Some(node) => draft.aim(runner, history, node),
            None => draft.note(Outcome::Rejected(Stop::NothingThere)),
        }
    }
    runner.dispatch_key(event);
    if let Some(mut draft) = draft {
        let by = if runner.focus() == before {
            By::View
        } else {
            By::Focus
        };
        draft.note(outcome_of(
            runner,
            before.unwrap_or_else(|| runner.root()),
            by,
        ));
        draft.finish(history, (0.0, 0.0));
    }
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// What was done to this window lately. It is kept here and nowhere else.
    pub fn history(&self) -> &History {
        &self.s.history
    }

    pub fn history_mut(&mut self) -> &mut History {
        &mut self.s.history
    }

    /// Does what was asked for and keeps a record of it. What is done on the way to something
    /// else belongs to that.
    pub(crate) fn recorded<R>(
        &mut self,
        route: Route,
        step: Step,
        act: impl FnOnce(&mut Self) -> R,
    ) -> R {
        if self.s.draft.is_some() {
            return act(self);
        }
        let route = self.s.route.unwrap_or(route);
        self.s.draft = Draft::begin(&mut self.s.history, self.s.anim_base, route, step);
        let said = act(self);
        if let Some(draft) = self.s.draft.take() {
            draft.finish(&mut self.s.history, self.s.cursor);
        }
        said
    }

    pub(super) fn recorded_key(&mut self, press: &KeyPress, act: impl FnOnce(&mut Self)) {
        let into = self.typed_into();
        let (step, letter) = step_of(press.to_runner_key().as_ref(), into);
        self.recorded(Route::Keyboard, step, |host| {
            if let Some(draft) = host.s.draft.as_mut() {
                draft.record.detail = letter;
            }
            if let Some(focus) = host.s.runner.as_ref().and_then(|runner| runner.focus()) {
                host.aim(focus);
            }
            act(host);
        });
    }

    /// The same for what assistive technology or a script asks of a control.
    pub(crate) fn recorded_request(
        &mut self,
        request: &A11yRequest,
        act: impl FnOnce(&mut Self) -> A11yDispatch,
    ) -> A11yDispatch {
        let step = Step::Ask(asked_for(&request.action));
        self.recorded(Route::Assistive, step, |host| {
            let node = match request.target {
                A11yTarget::Node(node) => Some(node),
                A11yTarget::Produced(_) => None,
            };
            if let Some(node) = node {
                host.aim(node);
            }
            let said = act(host);
            host.note(match said {
                A11yDispatch::Handled => Outcome::Handled(answered_by(request)),
                A11yDispatch::Unchanged => Outcome::Unchanged,
                A11yDispatch::Unhandled => Outcome::Unhandled,
                A11yDispatch::ProducerDeclined => Outcome::Rejected(Stop::Declined),
                A11yDispatch::Rejected(refused) => {
                    let runner = host.s.runner.as_ref();
                    let why = runner
                        .zip(node)
                        .and_then(|(runner, node)| runner.unavailable(node));
                    stop_of(refused, node, why.map(Stop::from))
                },
            });
            said
        })
    }

    pub(crate) fn refuse_a11y_request(
        &mut self,
        request: &A11yRequest,
        refused: A11yRejection,
    ) -> A11yDispatch {
        self.recorded_request(request, |_| A11yDispatch::Rejected(refused))
    }

    pub(super) fn typed_into(&self) -> TypedInto {
        let runner = self.s.runner.as_ref();
        runner.map_or(TypedInto::Nothing, focused_text::typed_into)
    }

    /// Says what this is done to, while that is still as it was. The first one counts.
    pub(crate) fn aim(&mut self, node: NodeId) {
        let draft = self.s.draft.as_ref();
        if draft.is_some_and(|draft| draft.record.target.is_none()) {
            self.aim_anew(node);
        }
    }

    pub(crate) fn aim_anew(&mut self, node: NodeId) {
        if let (Some(draft), Some(runner)) = (self.s.draft.as_mut(), self.s.runner.as_ref()) {
            draft.aim(runner, &self.s.history, node);
        }
    }

    /// Something has scrolled, or is about to.
    pub(crate) fn aim_at_scrolled(&mut self, target: ScrollTarget) {
        match target {
            ScrollTarget::Element(node) => self.aim_anew(node),
            ScrollTarget::Document => {
                if let Some(draft) = self.s.draft.as_mut() {
                    draft.record.target = None;
                }
            },
        }
    }

    /// Of all that is noted the one that says most counts.
    pub(crate) fn note(&mut self, outcome: Outcome) {
        if let Some(draft) = self.s.draft.as_mut() {
            draft.note(outcome);
        }
    }

    pub(crate) fn handled_by(&mut self, by: By) {
        self.note(Outcome::Handled(by));
    }

    pub(crate) fn stopped(&mut self, stop: Stop) {
        self.note(Outcome::Rejected(stop));
    }

    /// What came of the last dispatch, which went to `node`.
    pub(crate) fn note_dispatch(&mut self, node: NodeId, by: By) {
        if let (Some(draft), Some(runner)) = (self.s.draft.as_mut(), self.s.runner.as_ref()) {
            draft.note(outcome_of(runner, node, by));
        }
    }

    /// A release has become a click. After a drag it is one only if something took it.
    pub(super) fn note_click(&mut self, node: NodeId, count: u8) {
        if let (Some(draft), Some(runner)) = (self.s.draft.as_mut(), self.s.runner.as_ref()) {
            if draft.record.outcome == Outcome::Unhandled
                || runner.outcome() != DispatchOutcome::Unhandled
            {
                draft.record.step = Step::Click {
                    button: PointerButton::Primary,
                    count,
                };
            }
        }
        self.note_dispatch(node, By::View);
    }

    /// Whether something follows the pointer now.
    fn drags(&self) -> bool {
        let runner = self.s.runner.as_ref();
        self.s.scrollbar_drag.is_some()
            || self.s.leaf_gesture.is_some()
            || self.s.text_drag.is_some()
            || runner.is_some_and(|runner| runner.pointer_capture().is_some())
    }

    pub(super) fn step_of_move(&self) -> Step {
        if self.drags() {
            Step::Drag { moves: 1 }
        } else {
            Step::Move { moves: 1 }
        }
    }

    /// Lets go of what the pointer holds. If it holds nothing there is nothing to tell.
    pub(super) fn recorded_end(&mut self, step: Step, act: impl FnOnce(&mut Self)) {
        if self.s.pressed.is_some() || self.drags() {
            self.recorded(Route::Pointer, step, act);
        } else {
            act(self);
        }
    }
}

#[cfg(test)]
mod tests;
