use crate::pod::{GenetElement, GenetElementMut};
use genet_scripted_dom::NodeId;
use layout_dom_api::LayoutDomMut;
use meristem::{AppendVec, ElementSplice, Mut};

struct VecSplice<'v, 's, T> {
    v: &'v mut Vec<T>,
    scratch: &'s mut Vec<T>,
    ix: usize,
}

impl<'v, 's, T> VecSplice<'v, 's, T> {
    fn new(v: &'v mut Vec<T>, scratch: &'s mut Vec<T>) -> Self {
        Self { v, scratch, ix: 0 }
    }

    fn skip(&mut self, n: usize) {
        let v_len = self.v.len();
        let new_ix = self.ix + n;
        if v_len < new_ix {
            let s_len = self.scratch.len();
            if v_len + s_len < new_ix {
                unreachable!("This is a bug, please report an issue about `ElementSplice::skip`");
            }
            let new_scratch_len = s_len - (new_ix - v_len);
            self.v.extend(self.scratch.splice(new_scratch_len.., []));
        }
        self.ix += n;
    }

    fn delete_next(&mut self) -> T {
        self.clear_tail();
        self.scratch
            .pop()
            .expect("This is a bug, please report an issue about `ElementSplice::delete`")
    }

    fn insert(&mut self, value: T) {
        self.clear_tail();
        self.v.push(value);
        self.ix += 1;
    }

    fn next_pending(&mut self) -> Option<&mut T> {
        if self.ix < self.v.len() {
            self.v.get_mut(self.ix)
        } else {
            self.scratch.last_mut()
        }
    }

    fn mutate(&mut self) -> &mut T {
        if self.v.len() == self.ix {
            self.v.push(self.scratch.pop().unwrap());
        }
        let ix = self.ix;
        self.ix += 1;
        &mut self.v[ix]
    }

    fn clear_tail(&mut self) {
        if self.v.len() > self.ix {
            self.scratch.extend(self.v.splice(self.ix.., []).rev());
        }
    }

    fn pending_at(&mut self, n: usize) -> Option<&T> {
        self.clear_tail();
        self.scratch
            .len()
            .checked_sub(1 + n)
            .and_then(|i| self.scratch.get(i))
    }

    fn hoist_pending(&mut self, n: usize) -> bool {
        self.clear_tail();
        let Some(i) = self.scratch.len().checked_sub(1 + n) else {
            return false;
        };
        let hoisted = self.scratch.remove(i);
        self.scratch.push(hoisted);
        true
    }

    fn take_next_pending(&mut self) -> Option<T> {
        self.clear_tail();
        self.scratch.pop()
    }

    fn push_next_pending(&mut self, value: T) {
        self.clear_tail();
        self.scratch.push(value);
    }
}

pub struct GenetChildrenSplice<'a, 'b, 'c> {
    scratch: &'a mut AppendVec<GenetElement>,
    children: VecSplice<'b, 'c, GenetElement>,
    ix: usize,
    parent: NodeId,
    dom: crate::DomHandle,
    parent_was_removed: bool,
}

impl<'a, 'b, 'c> GenetChildrenSplice<'a, 'b, 'c> {
    pub fn new(
        scratch: &'a mut AppendVec<GenetElement>,
        children: &'b mut Vec<GenetElement>,
        vec_splice_scratch: &'c mut Vec<GenetElement>,
        parent: NodeId,
        dom: crate::DomHandle,
        parent_was_removed: bool,
    ) -> Self {
        Self {
            scratch,
            children: VecSplice::new(children, vec_splice_scratch),
            ix: 0,
            parent,
            dom,
            parent_was_removed,
        }
    }

    fn next_sibling(&mut self) -> Option<NodeId> {
        self.children.next_pending().map(|p| p.node)
    }
}

impl ElementSplice<GenetElement> for GenetChildrenSplice<'_, '_, '_> {
    fn with_scratch<R>(&mut self, f: impl FnOnce(&mut AppendVec<GenetElement>) -> R) -> R {
        let ret = f(self.scratch);
        if !self.scratch.is_empty() {
            let drained: Vec<GenetElement> = self.scratch.drain().collect();
            for element in drained {
                let reference = self.next_sibling();
                self.dom
                    .borrow_mut()
                    .insert_before(self.parent, element.node, reference);
                self.ix += 1;
                self.children.insert(element);
            }
        }
        ret
    }

    fn insert(&mut self, element: GenetElement) {
        let reference = self.next_sibling();
        self.dom
            .borrow_mut()
            .insert_before(self.parent, element.node, reference);
        self.ix += 1;
        self.children.insert(element);
    }

    fn mutate<R>(&mut self, f: impl FnOnce(Mut<'_, GenetElement>) -> R) -> R {
        let dom = self.dom.clone();
        let parent = self.parent;
        let child = self.children.mutate();
        let ret = f(GenetElementMut {
            node: &mut child.node,
            dom,
            parent: Some(parent),
        });
        self.ix += 1;
        ret
    }

    fn skip(&mut self, n: usize) {
        self.children.skip(n);
        self.ix += n;
    }

    fn index(&self) -> usize {
        self.ix
    }

    fn delete<R>(&mut self, f: impl FnOnce(Mut<'_, GenetElement>) -> R) -> R {
        let dom = self.dom.clone();
        let parent = self.parent;
        let mut child = self.children.delete_next();
        let node = child.node;
        let ret = f(GenetElementMut {
            node: &mut child.node,
            dom,
            parent: Some(parent),
        });
        if !self.parent_was_removed {
            self.dom.borrow_mut().remove(node);
        }
        ret
    }

    fn hoist_pending(&mut self, n: usize) -> bool {
        if n == 0 {
            return true;
        }
        let Some(reference) = self.next_sibling() else {
            return false;
        };
        let Some(node) = self.children.pending_at(n).map(|e| e.node) else {
            return false;
        };
        if !self.children.hoist_pending(n) {
            return false;
        }
        self.dom
            .borrow_mut()
            .move_before(self.parent, node, Some(reference));
        true
    }

    fn extract_pending(&mut self) -> Option<GenetElement> {
        self.children.take_next_pending()
    }

    fn adopt_pending(&mut self, element: GenetElement) -> Result<(), GenetElement> {
        let reference = self.next_sibling();
        self.dom
            .borrow_mut()
            .move_before(self.parent, element.node, reference);
        self.children.push_next_pending(element);
        Ok(())
    }
}
