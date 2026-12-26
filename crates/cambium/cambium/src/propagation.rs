use std::cell::Cell;
use std::rc::Rc;

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::TextDirection;

use crate::runner::{InCell, ItemFocus};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum EditProgress {
    #[default]
    Offered,
    Taken,
    Unchanged,
}

#[derive(Clone, Copy, Debug, Default)]
struct Flags {
    edit: EditProgress,
    stop: bool,
    stop_immediate: bool,
    default_prevented: bool,
    key_target: Option<NodeId>,
    in_cell: Option<(NodeId, InCell)>,
    clicked: Option<NodeId>,
    right_to_left: bool,
    item_focus: Option<(NodeId, ItemFocus)>,
}

#[derive(Clone, Debug)]
pub struct Propagation {
    flags: Rc<Cell<Flags>>,
}

impl Default for Propagation {
    fn default() -> Self {
        Self::new()
    }
}

impl Propagation {
    pub(crate) fn set_key_target(&self, target: Option<NodeId>) {
        let mut flags = self.flags.get();
        flags.key_target = target;
        self.flags.set(flags);
    }

    pub(crate) fn set_in_cell(&self, place: Option<(NodeId, InCell)>) {
        let mut flags = self.flags.get();
        flags.in_cell = place;
        self.flags.set(flags);
    }

    /// The control that a click is on.
    pub(crate) fn set_clicked(&self, control: Option<NodeId>) {
        let mut flags = self.flags.get();
        flags.clicked = control;
        self.flags.set(flags);
    }

    /// Tells what hears the event at this node which way that part of the window reads.
    pub(crate) fn say_direction(&self, dom: &ScriptedDom, node: NodeId) {
        self.set_right_to_left(TextDirection::of(dom, node) == TextDirection::Rtl);
    }

    pub(crate) fn set_right_to_left(&self, right_to_left: bool) {
        let mut flags = self.flags.get();
        flags.right_to_left = right_to_left;
        self.flags.set(flags);
    }

    /// Whether the element whose handler asks is in a part that reads from right to left.
    pub fn reads_right_to_left(&self) -> bool {
        self.flags.get().right_to_left
    }

    /// A place across a width, measured from the side where lines begin.
    pub(crate) fn from_start(&self, x: f32, width: f32) -> f32 {
        if self.reads_right_to_left() {
            width - x
        } else {
            x
        }
    }

    /// Whether a click is on a control inside this node, which hears of it.
    pub(crate) fn is_for_control_in(&self, node: NodeId) -> bool {
        self.flags
            .get()
            .clicked
            .is_some_and(|control| control != node)
    }

    /// Where the focus is in the cell whose handler asks.
    pub(crate) fn in_cell(&self) -> InCell {
        let flags = self.flags.get();
        match flags.in_cell {
            Some((cell, place)) if flags.key_target == Some(cell) => place,
            Some(_) => InCell::Within,
            None => InCell::Plain,
        }
    }

    /// Once this key is answered, the focus goes to an item of the list around the element whose
    /// handler asks for it.
    pub(crate) fn request_item_focus(&self, item: ItemFocus) {
        let mut flags = self.flags.get();
        if let Some(from) = flags.key_target {
            flags.item_focus = Some((from, item));
        }
        self.flags.set(flags);
    }

    pub(crate) fn take_item_focus(&self) -> Option<(NodeId, ItemFocus)> {
        let mut flags = self.flags.get();
        let asked = flags.item_focus.take();
        self.flags.set(flags);
        asked
    }

    pub(crate) fn edit(&self) -> EditProgress {
        self.flags.get().edit
    }

    pub(crate) fn set_edit(&self, edit: EditProgress) {
        let mut flags = self.flags.get();
        flags.edit = edit;
        self.flags.set(flags);
    }

    pub fn new() -> Self {
        Self {
            flags: Rc::new(Cell::new(Flags::default())),
        }
    }

    pub fn stop_propagation(&self) {
        let mut f = self.flags.get();
        f.stop = true;
        self.flags.set(f);
    }

    pub fn stop_immediate_propagation(&self) {
        let mut f = self.flags.get();
        f.stop = true;
        f.stop_immediate = true;
        self.flags.set(f);
    }

    pub fn prevent_default(&self) {
        let mut f = self.flags.get();
        f.default_prevented = true;
        self.flags.set(f);
    }

    pub fn stopped(&self) -> bool {
        self.flags.get().stop
    }

    pub(crate) fn stopped_immediately(&self) -> bool {
        self.flags.get().stop_immediate
    }

    pub fn default_prevented(&self) -> bool {
        self.flags.get().default_prevented
    }
}
