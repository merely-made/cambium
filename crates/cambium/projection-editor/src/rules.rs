use std::sync::atomic::{AtomicU32, Ordering};

use backstep::History;
use scenograph::presentation::draft::RuleSetDraft;
use scenograph::presentation::{Context, Issue, PRESENTATION_RULE_VERSION, Resolution, RuleSet};

const HISTORY_LIMIT: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub struct SavedState {
    pub generation: u64,
    pub rules: RuleSet,
    pub undo: Vec<RuleSet>,
    pub redo: Vec<RuleSet>,
}
impl SavedState {
    pub fn empty() -> Self {
        Self {
            generation: 0,
            rules: RuleSet {
                version: PRESENTATION_RULE_VERSION,
                rules: Vec::new(),
            },
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.undo.len() > HISTORY_LIMIT || self.redo.len() > HISTORY_LIMIT {
            return Err("saved history exceeds 32 steps".into());
        }
        for rules in std::iter::once(&self.rules)
            .chain(&self.undo)
            .chain(&self.redo)
        {
            rules
                .validate()
                .map_err(|e| format!("Invalid saved presentation rules: {e:?}"))?;
        }
        Ok(())
    }
}

static NEXT_WORKSPACE: AtomicU32 = AtomicU32::new(1);

fn workspace_identity() -> u32 {
    let mut current = NEXT_WORKSPACE.load(Ordering::Relaxed);
    loop {
        let next = current
            .checked_add(1)
            .expect("presentation workspace identity exhausted");
        match NEXT_WORKSPACE.compare_exchange_weak(
            current,
            next,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => return current,
            Err(observed) => current = observed,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperationId {
    workspace: u32,
    sequence: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveKind {
    Apply,
    Undo,
    Redo,
}
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedOperation {
    pub id: OperationId,
    pub state: SavedState,
}

struct Draft {
    value: RuleSetDraft,
    history: History<RuleSetDraft, String>,
}
pub struct RuleWorkspace {
    identity: u32,
    saved: SavedState,
    draft: Option<Draft>,
    pending: Option<PreparedOperation>,
    next_operation: u64,
}
impl RuleWorkspace {
    pub fn new(saved: SavedState) -> Result<Self, String> {
        saved.validate()?;
        let identity = workspace_identity();
        Ok(Self {
            identity,
            saved,
            draft: None,
            pending: None,
            next_operation: 0,
        })
    }
    pub fn committed(&self) -> &RuleSet {
        &self.saved.rules
    }
    pub fn saved_state(&self) -> &SavedState {
        &self.saved
    }
    pub fn draft(&self) -> Option<&RuleSetDraft> {
        self.draft.as_ref().map(|d| &d.value)
    }
    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn dirty(&self) -> bool {
        self.draft()
            .is_some_and(|d| d != &RuleSetDraft::from(&self.saved.rules))
    }
    pub fn generation(&self) -> u64 {
        self.saved.generation
    }
    pub fn can_undo(&self) -> bool {
        !self.busy()
            && self
                .draft
                .as_ref()
                .map_or(!self.saved.undo.is_empty(), |d| d.history.can_undo())
    }
    pub fn can_redo(&self) -> bool {
        !self.busy()
            && self
                .draft
                .as_ref()
                .map_or(!self.saved.redo.is_empty(), |d| d.history.can_redo())
    }
    fn idle(&self) -> Result<(), String> {
        if self.busy() {
            Err("Wait for the presentation save to finish".into())
        } else {
            Ok(())
        }
    }
    pub fn begin(&mut self) -> Result<(), String> {
        self.idle()?;
        if self.draft.is_none() {
            self.draft = Some(Draft {
                value: RuleSetDraft::from(&self.saved.rules),
                history: History::new().with_cap(HISTORY_LIMIT).with_window(400),
            });
        }
        Ok(())
    }
    pub fn edit(
        &mut self,
        key: Option<String>,
        now_ms: u64,
        change: impl FnOnce(&mut RuleSetDraft),
    ) -> Result<(), String> {
        self.idle()?;
        let draft = self.draft.as_mut().ok_or("Begin a rule draft first")?;
        let mut next = draft.value.clone();
        change(&mut next);
        if !next.within_limits() {
            return Err("rule draft exceeds its 256-rule / 1 MiB limit".into());
        }
        if next != draft.value {
            draft.history.record(draft.value.clone(), key, now_ms);
            draft.value = next;
        }
        Ok(())
    }
    pub fn undo_draft(&mut self, redo: bool) -> Result<(), String> {
        self.idle()?;
        let draft = self.draft.as_mut().ok_or("No rule draft is open")?;
        let next = if redo {
            draft.history.redo(draft.value.clone())
        } else {
            draft.history.undo(draft.value.clone())
        };
        if let Some(next) = next {
            draft.value = next;
        }
        Ok(())
    }
    pub fn discard(&mut self) -> Result<(), String> {
        self.idle()?;
        self.draft = None;
        Ok(())
    }
    pub fn rules(&self) -> Result<RuleSet, Vec<Issue>> {
        self.draft()
            .map_or_else(|| Ok(self.saved.rules.clone()), RuleSetDraft::validate)
    }
    pub fn preview(&self, context: &Context) -> Result<Resolution, Vec<Issue>> {
        self.rules()?.resolve(context)
    }
    pub fn prepare(&mut self, kind: SaveKind) -> Result<PreparedOperation, String> {
        self.idle()?;
        let mut next = self.saved.clone();
        match kind {
            SaveKind::Apply => {
                let rules = self
                    .draft()
                    .ok_or("No rule draft is open")?
                    .validate()
                    .map_err(|e| format!("Rule draft refused: {e:?}"))?;
                if rules == next.rules {
                    return Err("No rule changes to apply".into());
                }
                next.undo.push(next.rules.clone());
                if next.undo.len() > HISTORY_LIMIT {
                    next.undo.remove(0);
                }
                next.redo.clear();
                next.rules = rules;
            },
            SaveKind::Undo | SaveKind::Redo => {
                if self.editing() {
                    return Err("Discard or apply the draft before saved undo".into());
                }
                let (from, to) = if kind == SaveKind::Undo {
                    (&mut next.undo, &mut next.redo)
                } else {
                    (&mut next.redo, &mut next.undo)
                };
                let rules = from.pop().ok_or("No saved rule step is available")?;
                to.push(next.rules.clone());
                next.rules = rules;
            },
        }
        next.generation = next
            .generation
            .checked_add(1)
            .ok_or("presentation generation exhausted")?;
        next.validate()?;
        self.next_operation = self
            .next_operation
            .checked_add(1)
            .ok_or("presentation operation sequence exhausted")?;
        let operation = PreparedOperation {
            id: OperationId {
                workspace: self.identity,
                sequence: self.next_operation,
            },
            state: next,
        };
        self.pending = Some(operation.clone());
        Ok(operation)
    }
    pub fn finish(&mut self, id: OperationId, result: Result<(), String>) -> Result<bool, String> {
        let Some(pending) = self.pending.as_ref() else {
            return Ok(false);
        };
        if pending.id != id {
            return Ok(false);
        }
        let pending = self.pending.take().expect("checked pending operation");
        result?;
        self.saved = pending.state;
        self.draft = None;
        Ok(true)
    }
    pub fn reconcile(&mut self, saved: SavedState) -> Result<(), String> {
        self.idle()?;
        saved.validate()?;
        self.saved = saved;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
