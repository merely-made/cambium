//! Finds the text of a field that a request names by run and character.
use super::*;
use crate::retained_sync::NativeTree;
use accesskit::{Node, Role, TextPosition, TextSelection};
use cambium_rootstock::{CaretAffinity, CaretPosition, CaretSelection, ScrollAlign};

impl NativeTree {
    pub fn is_run(&self, id: A11yNodeId) -> bool {
        self.node(id)
            .is_some_and(|node| node.role() == Role::TextRun)
    }

    /// A selection in bytes of the field's text. None when it names a run the field no longer has.
    pub fn selection(&self, field: A11yNodeId, selection: TextSelection) -> Option<CaretSelection> {
        Some(CaretSelection {
            anchor: self.caret(field, selection.anchor)?,
            focus: self.caret(field, selection.focus)?,
        })
    }

    /// Turns scrolling to a run into scrolling to its text.
    pub fn scroll_to_run(&self, run: A11yNodeId, action: A11yAction) -> Option<A11yAction> {
        let A11yAction::ScrollIntoView(align) = action else {
            return None;
        };
        let (field, _) = self
            .tree
            .nodes
            .iter()
            .find(|(_, node)| node.children().contains(&run))?;
        let last = self.node(run)?.character_lengths().len().saturating_sub(1);
        let character_index = if align == ScrollAlign::End { last } else { 0 };
        let position = TextPosition {
            node: run,
            character_index,
        };
        let byte = self.caret(*field, position)?.byte;
        Some(A11yAction::ScrollTextIntoView { byte, align })
    }

    fn caret(&self, field: A11yNodeId, position: TextPosition) -> Option<CaretPosition> {
        let runs = self.node(field)?.children();
        let at = runs.iter().position(|run| *run == position.node)?;
        let read = |run: &A11yNodeId| self.node(*run).filter(|node| node.role() == Role::TextRun);
        let mut byte = 0;
        for run in &runs[..at] {
            byte += read(run)?.value()?.len();
        }
        let run = read(&runs[at])?;
        let lengths = run.character_lengths();
        let before = lengths.get(..position.character_index)?;
        byte += before
            .iter()
            .map(|length| usize::from(*length))
            .sum::<usize>();
        Some(CaretPosition {
            byte,
            affinity: if before.len() == lengths.len() && wraps_after(run) && at + 1 < runs.len() {
                CaretAffinity::Upstream
            } else {
                CaretAffinity::Downstream
            },
        })
    }
}

/// Whether the text goes on under this run without a line break.
fn wraps_after(run: &Node) -> bool {
    run.next_on_line().is_none()
        && run
            .value()
            .is_some_and(|text| !text.ends_with(['\n', '\r']))
}
