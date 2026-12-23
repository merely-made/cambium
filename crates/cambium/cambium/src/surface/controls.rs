use std::panic::{AssertUnwindSafe, catch_unwind};

use super::{ContainedSession, RetainedSurfaceSession};

pub const STALE_CONTROLS: &str = "The controls changed. Look at them again.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceControlOption {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceControlKind {
    Choice {
        options: Vec<SurfaceControlOption>,
        selected: Option<String>,
    },
    Toggle { on: bool },
    Action,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceControl {
    pub id: String,
    pub label: String,
    pub group: String,
    pub kind: SurfaceControlKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceControls {
    pub revision: String,
    pub controls: Vec<SurfaceControl>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceControlSubmission {
    pub revision: String,
    pub id: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceControlValue {
    Choose(String),
    Set(bool),
    Press,
}

impl SurfaceControls {
    pub fn admit(
        &self,
        submission: &SurfaceControlSubmission,
    ) -> Result<SurfaceControlValue, String> {
        if submission.revision != self.revision {
            return Err(STALE_CONTROLS.into());
        }
        let control = self
            .controls
            .iter()
            .find(|control| control.id == submission.id)
            .ok_or("That control is no longer offered.")?;
        match (&control.kind, submission.value.as_str()) {
            (SurfaceControlKind::Choice { options, .. }, value) => options
                .iter()
                .any(|option| option.id == value)
                .then(|| SurfaceControlValue::Choose(value.to_owned()))
                .ok_or_else(|| "That option is not offered.".into()),
            (SurfaceControlKind::Toggle { .. }, "on") => Ok(SurfaceControlValue::Set(true)),
            (SurfaceControlKind::Toggle { .. }, "off") => Ok(SurfaceControlValue::Set(false)),
            (SurfaceControlKind::Toggle { .. }, _) => Err("A toggle is set on or off.".into()),
            (SurfaceControlKind::Action, "") => Ok(SurfaceControlValue::Press),
            (SurfaceControlKind::Action, _) => Err("A button takes no value.".into()),
        }
    }
}

impl<S: RetainedSurfaceSession> ContainedSession<S> {
    pub(super) fn submit_control_contained(
        &mut self,
        submission: SurfaceControlSubmission,
    ) -> Result<(), String> {
        if self.failed() {
            return Err("The surface is unavailable.".into());
        }
        match catch_unwind(AssertUnwindSafe(|| self.session.submit_control(submission))) {
            Ok(result) => result,
            Err(payload) => {
                self.record("submit_control", payload);
                Err("The surface is unavailable.".into())
            },
        }
    }
}

#[cfg(test)]
mod tests;
