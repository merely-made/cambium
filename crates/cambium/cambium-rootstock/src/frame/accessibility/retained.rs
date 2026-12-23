use std::rc::Rc;

use super::super::*;
use crate::semantics::retained::{RetainedSemantics, Source};
use crate::semantics::text::FieldSelection;

pub(crate) struct RetainedPublication {
    adapter: usize,
    owner: Rc<std::cell::Cell<bool>>,
    dom: std::rc::Weak<std::cell::RefCell<crate::ScriptedDom>>,
    document: NodeId,
    semantics: RetainedSemantics,
}

impl RetainedPublication {
    pub(super) fn published(
        &self,
    ) -> (
        &crate::SemanticProjection,
        &HashMap<accesskit::NodeId, usize>,
    ) {
        self.semantics.published()
    }
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// What the focused field has selected, as the app that owns its text says.
    pub(super) fn field_selection(&self) -> Option<FieldSelection> {
        let runner = self.s.runner.as_ref()?;
        let slot = (self.hooks.focused_text)(runner)?;
        Some(FieldSelection {
            field: slot.node,
            selection: (slot.get)(runner.state()).caret_selection(),
        })
    }

    pub(super) fn sync_a11y_composed(&mut self, layout_scale: f64) -> crate::A11ySync {
        let selection = self.field_selection();
        let s = &mut self.s;
        let runner = s.runner.as_ref().expect("publication requires a runner");
        let layout = s.layout.as_mut().expect("publication requires layout");
        let adapter = s.a11y.as_mut().expect("publication requires an adapter");
        let (dom, mount) = (runner.dom(), runner.mount());
        let dom_ref = dom.borrow();
        let view = crate::WindowDom::new(&dom_ref, mount);
        let (drained, pending) = dom_ref.pending_mutations();
        let pending = pending.len();
        // The journal covers the DOM, so it says nothing certain about a window that is part of it.
        let whole = view.document() == dom_ref.document();
        let journal = layout
            .take_a11y_journal()
            .filter(|journal| whole && journal.is_complete(drained, pending));
        let address = std::ptr::from_ref(&**adapter).cast::<()>() as usize;
        let (leaves, producers) = (&s.shared.leaves, &s.shared.producers);
        let kept = s.a11y_retained.as_mut().filter(|kept| {
            kept.adapter == address
                && Rc::ptr_eq(&kept.owner, &s.a11y_owner)
                && kept.dom.ptr_eq(&Rc::downgrade(&dom))
                && kept.document == view.document()
        });
        let source = Source {
            dom: &view,
            layout: &*layout,
            focus: runner.focus().map(|node| view.opaque_id(node)),
            selection,
            leaves,
            producers,
        };
        if let Some(kept) = kept {
            kept.semantics.update(&source, journal);
        } else {
            s.a11y_retained = Some(RetainedPublication {
                adapter: address,
                owner: s.a11y_owner.clone(),
                dom: Rc::downgrade(&dom),
                document: view.document(),
                semantics: RetainedSemantics::new(&source),
            });
        }
        layout.begin_a11y_journal(drained);
        let composed = s
            .a11y_retained
            .as_ref()
            .expect("retained above")
            .semantics
            .composed(leaves, producers);
        adapter.sync_composed(
            &crate::A11yOwner::new(&s.a11y_owner),
            &view,
            composed,
            layout_scale,
        )
    }
}
