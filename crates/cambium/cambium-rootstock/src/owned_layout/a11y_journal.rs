use std::collections::HashSet;

use layout_dom_api::DomMutation;

use super::OwnedLayout;
use crate::NodeId;

pub(crate) struct A11yJournal {
    start: u64,
    pub mutations: Vec<DomMutation<NodeId>>,
    pub restyled: Option<HashSet<NodeId>>,
    pub full: bool,
}

impl A11yJournal {
    pub(crate) fn is_complete(&self, drained: u64, pending: usize) -> bool {
        pending == 0 && self.start.saturating_add(self.mutations.len() as u64) == drained
    }
}

impl OwnedLayout {
    pub(crate) fn begin_a11y_journal(&mut self, drained: u64) {
        self.a11y_journal = Some(A11yJournal {
            start: drained,
            mutations: Vec::new(),
            restyled: Some(HashSet::new()),
            full: false,
        });
    }

    pub(crate) fn take_a11y_journal(&mut self) -> Option<A11yJournal> {
        self.a11y_journal.take()
    }

    pub(crate) fn end_a11y_journal(&mut self) {
        self.a11y_journal = None;
    }

    pub(super) fn journal_batch(&mut self, mutations: &[DomMutation<NodeId>]) {
        let Some(journal) = self.a11y_journal.as_mut() else {
            return;
        };
        journal.mutations.extend_from_slice(mutations);
        match (journal.restyled.as_mut(), self.style.restyled_elements()) {
            (Some(all), Some(batch)) => all.extend(batch.iter().copied()),
            _ => journal.restyled = None,
        }
    }

    pub(crate) fn journal_full_layout(&mut self) {
        if let Some(journal) = self.a11y_journal.as_mut() {
            journal.full = true;
        }
    }
}
