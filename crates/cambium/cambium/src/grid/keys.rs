//! What a cell does while it has the focus, and what a press on it does.
use std::rc::Rc;

use meristem::ViewSequence;

use super::branch::{Branch, Leads};
use super::{GridAct, GridEvent, GridFocus, GridNavigation, GridPart, GridSelection, GridView};
use crate::optional_action::Given;
use crate::runner::{InCell, ItemFocus};
use crate::{
    El, ElementView, ExpandEvent, FocusWithin, GenetCtx, GenetElement, Key, KeyEvent, Modifiers,
    NamedKey, Pick, PointerClick, on_click, on_expand, on_focus_within, on_key, request_focus,
};

/// Tells the app what someone did in its grid, and brings its answer.
pub(super) type Tell<State, Action> = Rc<dyn Fn(&mut State, GridEvent) -> Option<Action>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CellKind {
    Header,
    Body,
    /// One that shows where its row lies in a tree.
    Branch(Branch),
    /// The one cell of a row that others lie under.
    Heading {
        expanded: bool,
    },
}

/// Where Tab stops in the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stop {
    pub(super) cell: GridFocus,
    pub(super) in_sight: bool,
}

/// How the cells of a grid answer keys and presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CellKeys {
    pub(super) ways: GridNavigation,
    pub(super) selection: GridSelection,
    pub(super) sorts: bool,
}

/// The keys of a grid for one of its rows, with where Tab stops if that is in the row. A table
/// has none.
pub(super) type RowKeys = Option<(CellKeys, Option<Stop>)>;

/// Has the app told when a cell is pressed, but not when something in it is that has a use for
/// the press.
fn pressable<State: 'static, Action: 'static>(
    cell: impl ElementView<State, Action>,
    at: GridFocus,
    act: impl Fn(Modifiers) -> Option<GridAct> + 'static,
    tell: Tell<State, Action>,
) -> impl ElementView<State, Action> {
    on_click(cell, move |state: &mut State, click: PointerClick| {
        let act = act(click.modifiers).filter(|_| !click.on_control);
        Given(act.and_then(|act| tell(state, GridEvent { at, act })))
    })
}

/// A cell that is a button in a table, where no key goes from cell to cell. The cell hears the
/// pointer and the button the keys, so that each can say which modifiers were held.
pub(super) fn button_in<State, Action, Seq>(
    cell: impl FnOnce(GridView<State, Action>) -> El<GridView<State, Action>, State, Action>,
    button: El<Seq, State, Action>,
    at: GridFocus,
    act: fn(Modifiers) -> GridAct,
    tell: &Tell<State, Action>,
) -> GridView<State, Action>
where
    State: 'static,
    Action: 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    let told = Rc::clone(tell);
    let button = button.attr("role", "button").attr("tabindex", "0");
    let button = on_key(button, move |state: &mut State, event: KeyEvent| {
        if !event.presses() {
            return Given(None);
        }
        event.prevent_default();
        let act = act(event.mods);
        Given(told(state, GridEvent { at, act }))
    });
    let cell = cell(Box::new(button));
    let told = Rc::clone(tell);
    Box::new(on_click(
        cell,
        move |state: &mut State, click: PointerClick| {
            let act = act(click.modifiers);
            Given(told(state, GridEvent { at, act }))
        },
    ))
}

impl CellKeys {
    /// Makes a cell one that can have the focus.
    pub(super) fn reachable<State, Action, Seq>(
        self,
        cell: El<Seq, State, Action>,
        (at, kind): (GridFocus, CellKind),
        stop: Option<Stop>,
        tell: &Tell<State, Action>,
    ) -> GridView<State, Action>
    where
        State: 'static,
        Action: 'static,
        Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
    {
        let stop = stop.filter(|stop| (stop.cell.row, stop.cell.col) == (at.row, at.col));
        let mut cell = cell.attr("tabindex", if stop.is_some() { "0" } else { "-1" });
        if let CellKind::Branch(Branch {
            expanded: Some(open),
            ..
        }) = kind
        {
            cell = cell.attr("aria-expanded", open.to_string());
        }
        let pressed = move |mods| self.pressed(kind, mods);
        if pressed(Modifiers::default()).is_some() {
            let cell = pressable(cell, at, pressed, Rc::clone(tell));
            self.with_focus(cell, (at, kind), stop, tell)
        } else {
            self.with_focus(cell, (at, kind), stop, tell)
        }
    }

    fn with_focus<State: 'static, Action: 'static>(
        self,
        cell: impl ElementView<State, Action>,
        (at, kind): (GridFocus, CellKind),
        stop: Option<Stop>,
        tell: &Tell<State, Action>,
    ) -> GridView<State, Action> {
        let (answers, follows) = (Rc::clone(tell), Rc::clone(tell));
        let cell = on_key(cell, move |state: &mut State, event: KeyEvent| {
            let told = self.answer(&event, at, kind);
            Given(told.and_then(|told| answers(state, told)))
        });
        let folds = Rc::clone(tell);
        let open = match kind {
            CellKind::Branch(branch) => branch.expanded,
            CellKind::Header | CellKind::Body | CellKind::Heading { .. } => None,
        };
        let cell = on_expand(cell, move |state: &mut State, wants: ExpandEvent| {
            let act = GridAct::Fold;
            let changes = (Some(wants.expanded) != open).then_some(GridEvent { at, act });
            Given(changes.and_then(|change| folds(state, change)))
        })
        .enabled(open.is_some());
        let cell = on_focus_within(cell, move |state: &mut State, focus: FocusWithin| {
            let act = GridAct::Go;
            let came = focus.within.then_some(GridEvent { at, act });
            Given(came.and_then(|came| follows(state, came)))
        });
        // The app knows already where a key leads. It has not heard of a press, nor that the
        // focus came back to a cell that is scrolled away.
        let is_news = stop.is_none_or(|stop| !stop.in_sight);
        let requested = stop.is_some_and(|stop| stop.cell.requested);
        Box::new(request_focus(cell.enabled(is_news), requested))
    }

    /// What a press on a cell does, besides bringing the focus there.
    fn pressed(self, kind: CellKind, mods: Modifiers) -> Option<GridAct> {
        let part = match (kind, self.selection) {
            (CellKind::Header, _) => return self.sorts.then_some(GridAct::Sort(mods)),
            (CellKind::Heading { .. }, _) => return Some(GridAct::Fold),
            (_, GridSelection::Nothing) => return None,
            (_, GridSelection::Cells) => GridPart::Cell,
            (_, GridSelection::Row | GridSelection::Rows) => GridPart::Row,
        };
        let how = if self.selection.takes_several() {
            Pick::by_press(mods)
        } else {
            Pick::Only
        };
        Some(GridAct::Select(part, how))
    }

    fn answer(self, event: &KeyEvent, at: GridFocus, kind: CellKind) -> Option<GridEvent> {
        if event.prop.default_prevented() {
            return None;
        }
        let plain = !event.is_shortcut();
        let named = match event.key {
            Key::Named(key) => Some(key),
            _ => None,
        };
        let goes = match event.prop.in_cell() {
            InCell::Within if plain && named == Some(NamedKey::Escape) => ItemFocus::Own,
            InCell::Within | InCell::Sole { uses_key: true } => return None,
            InCell::Above if plain && matches!(named, Some(NamedKey::Enter | NamedKey::F2)) => {
                ItemFocus::Inside
            },
            _ => {
                let told = self.leads_to(event, at, kind)?;
                event.prevent_default();
                event.prop.request_item_focus(ItemFocus::Stop);
                return told;
            },
        };
        event.prevent_default();
        event.prop.request_item_focus(goes);
        None
    }

    /// What a key does on a cell. `None` leaves it to what is around the grid, and `Some(None)`
    /// says that there is nothing to do.
    #[expect(clippy::option_option, reason = "a key at an edge is still the grid's")]
    fn leads_to(
        self,
        event: &KeyEvent,
        at: GridFocus,
        kind: CellKind,
    ) -> Option<Option<GridEvent>> {
        let here = |act| Some(Some(GridEvent { at, act }));
        let mods = event.mods;
        if let (CellKind::Branch(branch), Key::Named(key)) = (kind, &event.key) {
            let opens = (*key == NamedKey::ArrowRight) != self.ways.right_to_left;
            let leads = branch.leads(*key, opens, at.col == 0);
            match leads.filter(|_| !event.is_shortcut() && !mods.shift) {
                Some(Leads::Fold) => return here(GridAct::Fold),
                Some(Leads::To(row)) => {
                    let at = GridFocus::at(Some(row), at.col);
                    return Some(Some(GridEvent {
                        at,
                        act: GridAct::Go,
                    }));
                },
                None => {},
            }
        }
        let is_body = matches!(kind, CellKind::Body | CellKind::Branch(_));
        match (kind, &event.key) {
            (CellKind::Header, _) if event.presses() && self.sorts => here(GridAct::Sort(mods)),
            (CellKind::Heading { .. }, _) if event.presses() => here(GridAct::Fold),
            (
                CellKind::Heading { expanded },
                Key::Named(way @ (NamedKey::ArrowLeft | NamedKey::ArrowRight)),
            ) if !event.is_shortcut() => {
                let opens = (*way == NamedKey::ArrowRight) != self.ways.right_to_left;
                let act = GridAct::Fold;
                Some((opens != expanded).then_some(GridEvent { at, act }))
            },
            (_, Key::Named(NamedKey::Enter)) if is_body && event.presses() => here(GridAct::Open),
            (_, Key::Named(NamedKey::Space)) if is_body && !mods.alt && !mods.meta => {
                let (part, how) = self.by_space(mods)?;
                here(GridAct::Select(part, how))
            },
            (_, Key::Character(_)) => {
                if !Pick::is_all(event) || !self.selection.takes_several() {
                    return None;
                }
                here(GridAct::Select(GridPart::All, Pick::Only))
            },
            _ => {
                let to = self.ways.go(event, at)?;
                let went = (to.row, to.col) != (at.row, at.col);
                let act = self.on_the_way(mods.shift, at, to);
                Some(went.then_some(GridEvent { at: to, act }))
            },
        }
    }

    fn by_space(self, mods: Modifiers) -> Option<(GridPart, Pick)> {
        Some(match (self.selection, mods.shift, mods.ctrl) {
            (GridSelection::Nothing, ..) => return None,
            (GridSelection::Row, ..) => (GridPart::Row, Pick::Only),
            (GridSelection::Rows, ..) => (GridPart::Row, Pick::by_space(mods)),
            (GridSelection::Cells, true, _) => (GridPart::Row, Pick::Only),
            (GridSelection::Cells, _, true) => (GridPart::Column, Pick::Only),
            (GridSelection::Cells, ..) => (GridPart::Cell, Pick::Toggle),
        })
    }

    /// Shift takes a selection along.
    fn on_the_way(self, shift: bool, from: GridFocus, to: GridFocus) -> GridAct {
        match self.selection {
            GridSelection::Rows if shift && to.row.is_some() && to.row != from.row => {
                GridAct::Select(GridPart::Row, Pick::Through)
            },
            GridSelection::Cells if shift && to.row.is_some() => {
                GridAct::Select(GridPart::Cell, Pick::Through)
            },
            _ => GridAct::Go,
        }
    }
}
