use std::cell::Cell;
use std::rc::{Rc, Weak};

#[derive(Clone, Debug)]
pub struct A11yOwner(Weak<Cell<bool>>);

impl A11yOwner {
    pub fn new(marker: &Rc<Cell<bool>>) -> Self {
        Self(Rc::downgrade(marker))
    }

    pub fn is_live(&self) -> bool {
        self.0.upgrade().is_some_and(|owner| owner.get())
    }
}

impl PartialEq for A11yOwner {
    fn eq(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}
impl Eq for A11yOwner {}
