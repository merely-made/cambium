//! Rows of a grid that make a tree.
use std::rc::Rc;

use super::keys::Tell;
use super::{GridAct, GridEvent, GridFocus, GridView};
use crate::{NamedKey, PointerClick, el, on_click};

/// Pixels for each row that a row lies under.
const INDENT: usize = 16;

/// Where a row lies in a tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridBranch {
    pub key: String,
    /// How many rows it lies under.
    pub level: usize,
    /// Whether the rows that lie under it are shown. One with nothing under it has none.
    pub expanded: Option<bool>,
    /// Which it is of the rows that lie beside it, from 1, and how many those are.
    pub place: (usize, usize),
}

/// What a row needs to know of the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Branch {
    pub(super) level: usize,
    pub(super) expanded: Option<bool>,
    pub(super) place: (usize, usize),
    /// The row that it lies under.
    pub(super) parent: Option<usize>,
}

/// Where a key leads in the column that shows the tree.
pub(super) enum Leads {
    Fold,
    To(usize),
}

impl Branch {
    /// `opens` is for the arrow that points into the row, and `is_first` for the first column.
    pub(super) fn leads(self, key: NamedKey, opens: bool, is_first: bool) -> Option<Leads> {
        match (key, self.expanded) {
            (NamedKey::Enter, Some(_)) => Some(Leads::Fold),
            (NamedKey::ArrowLeft | NamedKey::ArrowRight, Some(open)) if open != opens => {
                Some(Leads::Fold)
            },
            (NamedKey::ArrowLeft | NamedKey::ArrowRight, _) if !opens && is_first => {
                self.parent.map(Leads::To)
            },
            _ => None,
        }
    }

    /// Puts a mark that opens and closes the row before what its cell holds.
    pub(super) fn cell<State: 'static, Action: 'static>(
        self,
        content: GridView<State, Action>,
        at: GridFocus,
        tell: &Tell<State, Action>,
    ) -> GridView<State, Action> {
        let mark = el::<_, State, Action>("span", ())
            .attr(
                "class",
                match self.expanded {
                    Some(true) => "grid-branch-mark grid-branch-open",
                    Some(false) => "grid-branch-mark grid-branch-closed",
                    None => "grid-branch-mark",
                },
            )
            .attr("aria-hidden", "true");
        let mark: GridView<State, Action> = match self.expanded {
            Some(_) => {
                let tell = Rc::clone(tell);
                Box::new(on_click(
                    mark,
                    move |state: &mut State, click: PointerClick| {
                        // The cell selects its row when it is pressed.
                        click.stop_propagation();
                        let act = GridAct::Fold;
                        crate::optional_action::Given(tell(state, GridEvent { at, act }))
                    },
                ))
            },
            None => Box::new(mark),
        };
        Box::new(
            el::<_, State, Action>("div", (mark, content))
                .attr("class", "grid-branch")
                .attr("style", format!("padding-left: {}px;", self.level * INDENT)),
        )
    }
}
