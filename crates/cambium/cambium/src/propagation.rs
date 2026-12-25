use std::cell::Cell;
use std::rc::Rc;

use genet_scripted_dom::NodeId;

use crate::runner::ItemFocus;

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
