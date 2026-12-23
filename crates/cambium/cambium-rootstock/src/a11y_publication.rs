use crate::A11yRequest;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum A11yAdapterState {
    Unobserved,
    NotConfigured,
    Detached,
    Unavailable,
    Installed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum A11yPublicationSkip {
    NotSynced,
    NoAdapter,
    NoWindow,
    NoRunner,
    NoLayout,
    PendingPresentation,
    NotRequested,
    OwnerEnded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum A11yPublicationRefusal {
    InvalidBindings,
    InvalidTree,
    AdapterInstall,
    DetachedMirror,
    DomWrite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum A11yPublicationOutcome {
    NotAttempted {
        reason: A11yPublicationSkip,
    },
    Submitted {
        nodes: usize,
        contribution_issues: usize,
    },
    Mirrored {
        nodes: usize,
        contribution_issues: usize,
    },
    Refused {
        reason: A11yPublicationRefusal,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct A11yPublication {
    pub adapter: A11yAdapterState,
    pub outcome: A11yPublicationOutcome,
}

impl Default for A11yPublication {
    fn default() -> Self {
        Self::skipped(A11yAdapterState::Unobserved, A11yPublicationSkip::NotSynced)
    }
}

impl A11yPublication {
    pub fn skipped(adapter: A11yAdapterState, reason: A11yPublicationSkip) -> Self {
        Self {
            adapter,
            outcome: A11yPublicationOutcome::NotAttempted { reason },
        }
    }

    pub fn refused(adapter: A11yAdapterState, reason: A11yPublicationRefusal) -> Self {
        Self {
            adapter,
            outcome: A11yPublicationOutcome::Refused { reason },
        }
    }
}

pub struct A11ySync {
    pub requests: Vec<A11yRequest>,
    pub publication: A11yPublication,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct A11yPublicationSnapshot {
    pub host: u64,
    pub sequence: u64,
    pub publication: A11yPublication,
}
