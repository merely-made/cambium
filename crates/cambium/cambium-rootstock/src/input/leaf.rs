use super::*;
use cambium::{
    KeyEvent, LeafHost, LeafPlace, LeafSignal, LeafTarget, OperationKind, leaf_modifiers,
};
use sprigging::{CancelReason, LeafInput, LeafModifiers, LeafRegistry, Size};

pub(super) use cambium::is_disabled as disabled;

impl<State, Logic, V, T> LeafHost for Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    fn leaf_gesture(&mut self) -> &mut Option<cambium::LeafGesture> {
        &mut self.s.leaf_gesture
    }

    fn leaf_on(&self, node: NodeId) -> Option<LeafTarget> {
        let runner = self.s.runner.as_ref()?;
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, runner.mount());
        if !view.contains(node) {
            return None;
        }
        cambium::leaf_target(&view, &self.s.shared.leaves, node, |node| {
            runner.operation_target(node, OperationKind::Leaf)
        })
    }

    fn leaf_is_shown(&self, node: NodeId) -> bool {
        self.s.runner.as_ref().is_some_and(|runner| {
            let dom = runner.dom();
            let dom = dom.borrow();
            crate::WindowDom::new(&dom, runner.mount()).contains(node)
        })
    }

    fn leaf_registry(&mut self) -> &mut LeafRegistry<u64> {
        &mut self.s.shared.leaves
    }

    fn leaf_signal(&mut self, target: &LeafTarget, signal: LeafSignal) {
        if let Some(runner) = self.s.runner.as_mut() {
            runner.dispatch_operation(target.owner, signal);
        }
    }

    fn leaf_focused_by_press(&mut self, node: NodeId) {
        self.s.text_drag = None;
        if let Some(runner) = self.s.runner.as_mut() {
            runner.note_press(node);
            self.after_dispatch();
        }
    }

    fn leaf_changed(&mut self) {
        self.after_dispatch();
    }
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    fn held_leaf_place(&self) -> Option<LeafPlace> {
        self.input_local(self.s.leaf_gesture.as_ref()?.node())
    }

    fn leaf_size(&self, node: Option<NodeId>) -> Size {
        let (_, (width, height)) = node
            .and_then(|node| self.input_local(node))
            .unwrap_or_default();
        Size { width, height }
    }

    fn held_modifiers(&self) -> LeafModifiers {
        leaf_modifiers(self.s.modifiers.into())
    }

    pub(super) fn leaf_pressed(&mut self, node: NodeId, button: PointerButton) -> bool {
        let place = self.input_local(node);
        self.press_leaf(node, self.s.pointer_id, button, self.held_modifiers(), place)
    }

    pub fn holds_pointer(&self, pointer: i32) -> bool {
        let captured = self
            .s
            .runner
            .as_ref()
            .and_then(|runner| runner.pointer_capture_owner());
        let gesture = self.s.leaf_gesture.as_ref();
        captured.is_some_and(|(id, _)| id == pointer)
            || gesture.is_some_and(|gesture| gesture.pointer() == pointer)
            || self.holds_press(pointer)
    }

    pub(super) fn leaf_moved(&mut self) -> bool {
        let place = self.held_leaf_place();
        self.move_leaf(self.s.pointer_id, self.held_modifiers(), place)
    }

    pub(super) fn leaf_released(&mut self, button: PointerButton) -> bool {
        let place = self.held_leaf_place();
        self.release_leaf(self.s.pointer_id, button, self.held_modifiers(), place)
    }

    pub(super) fn leaf_wheeled(&mut self, node: NodeId, delta: (f32, f32)) -> bool {
        let Some((local, (width, height))) = self.input_local(node) else {
            return false;
        };
        let input = LeafInput::Wheel {
            local,
            delta,
            modifiers: self.held_modifiers(),
        };
        self.tell_leaf_once(node, input, Size { width, height })
    }

    pub(super) fn leaf_keyed(&mut self, event: &KeyEvent) -> bool {
        let focus = self.s.runner.as_ref().and_then(|runner| runner.focus());
        self.key_leaf(focus, event, self.leaf_size(focus))
    }

    pub(crate) fn ask_leaf(
        &mut self,
        node: NodeId,
        action: accesskit::Action,
        data: Option<accesskit::ActionData>,
    ) -> bool {
        let size = self.leaf_size(Some(node));
        self.tell_leaf_once(node, LeafInput::Semantic { action, data }, size)
    }

    pub(crate) fn cancel_leaf(&mut self, reason: CancelReason) -> bool {
        LeafHost::cancel_leaf(self, reason)
    }

    pub(crate) fn settle_leaf_gesture(&mut self) {
        self.settle_leaf();
    }
}

#[cfg(test)]
mod tests;
