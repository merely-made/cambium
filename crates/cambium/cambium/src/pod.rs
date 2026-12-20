use crate::DomHandle;
use crate::context::GenetCtx;
use genet_scripted_dom::NodeId;
use layout_dom_api::LayoutDomMut;
use meristem::{AnyElement, Mut, SuperElement, ViewElement};

pub struct GenetElement {
    pub node: NodeId,
    pub dom: DomHandle,
}

impl GenetElement {
    pub fn new(node: NodeId, dom: DomHandle) -> Self {
        Self { node, dom }
    }
}

pub struct GenetElementMut<'a> {
    pub node: &'a mut NodeId,
    pub dom: DomHandle,
    pub parent: Option<NodeId>,
}

impl GenetElementMut<'_> {
    pub fn reborrow_mut(&mut self) -> GenetElementMut<'_> {
        GenetElementMut {
            node: self.node,
            dom: self.dom.clone(),
            parent: self.parent,
        }
    }
}

impl ViewElement for GenetElement {
    type Mut<'a> = GenetElementMut<'a>;
}

impl GenetElement {
    pub fn as_mut(&mut self) -> GenetElementMut<'_> {
        GenetElementMut {
            node: &mut self.node,
            dom: self.dom.clone(),
            parent: None,
        }
    }
}

impl SuperElement<Self, GenetCtx> for GenetElement {
    fn upcast(_ctx: &mut GenetCtx, child: Self) -> Self {
        child
    }

    fn with_downcast_val<R>(
        mut this: Mut<'_, Self>,
        f: impl FnOnce(Mut<'_, Self>) -> R,
    ) -> (Self::Mut<'_>, R) {
        let r = f(this.reborrow_mut());
        (this, r)
    }
}

impl AnyElement<Self, GenetCtx> for GenetElement {
    fn replace_inner(this: Self::Mut<'_>, child: Self) -> Self::Mut<'_> {
        if let Some(parent) = this.parent {
            let mut dom = this.dom.borrow_mut();
            dom.insert_before(parent, child.node, Some(*this.node));
            dom.remove(*this.node);
        }
        *this.node = child.node;
        this
    }
}
