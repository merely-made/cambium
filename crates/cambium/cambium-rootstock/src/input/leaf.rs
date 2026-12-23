use super::*;
use crate::document_projection::ARIA_DISABLED_ATTRIBUTE;
use cambium::{KeyEvent, LeafSignal, OperationKind};
use layout_dom_api::LayoutDom;
use sprigging::{
    CancelReason, InteractionId, LeafButton, LeafEvent, LeafInput, LeafKey, LeafLifetime,
    LeafModifiers, LeafPhase, Size,
};

pub(crate) struct LeafGesture {
    held: Held,
    interaction: InteractionId,
    button: PointerButton,
    pointer: i32,
    input: LeafInput,
    size: Size,
    heard: bool,
}

#[derive(Clone)]
struct Held {
    node: NodeId,
    owner: NodeId,
    key: u64,
    occurrence: LeafLifetime,
}

fn button_of(button: PointerButton) -> LeafButton {
    match button {
        PointerButton::Primary => LeafButton::Primary,
        PointerButton::Secondary => LeafButton::Secondary,
        PointerButton::Auxiliary => LeafButton::Auxiliary,
    }
}

fn modifiers_of(modifiers: cambium::Modifiers) -> LeafModifiers {
    LeafModifiers {
        shift: modifiers.shift,
        ctrl: modifiers.ctrl,
        alt: modifiers.alt,
        meta: modifiers.meta,
    }
}

fn key_of(key: &cambium::Key) -> Option<LeafKey> {
    use cambium::NamedKey as Named;
    Some(match key {
        cambium::Key::Character(text) => LeafKey::Character(text.clone()),
        cambium::Key::Composition(_) => return None,
        cambium::Key::Named(named) => match named {
            Named::ArrowLeft => LeafKey::Left,
            Named::ArrowRight => LeafKey::Right,
            Named::ArrowUp => LeafKey::Up,
            Named::ArrowDown => LeafKey::Down,
            Named::Home => LeafKey::Home,
            Named::End => LeafKey::End,
            Named::PageUp => LeafKey::PageUp,
            Named::PageDown => LeafKey::PageDown,
            Named::Enter => LeafKey::Enter,
            Named::Space => LeafKey::Space,
            Named::Escape => LeafKey::Escape,
            Named::Delete => LeafKey::Delete,
            Named::Backspace => LeafKey::Backspace,
            Named::Tab
            | Named::F10
            | Named::Insert
            | Named::ContextMenu
            | Named::Alt
            | Named::Other => {
                return None;
            },
        },
    })
}

pub(super) fn disabled<D: LayoutDom<NodeId = NodeId>>(dom: &D, node: NodeId) -> bool {
    let says = |node, name: &str| dom.attribute(node, &Default::default(), &name.into());
    let mut at = Some(node);
    while let Some(node) = at {
        if says(node, cambium::DISABLED_ATTRIBUTE).is_some()
            || says(node, ARIA_DISABLED_ATTRIBUTE) == Some("true")
        {
            return true;
        }
        at = dom.parent(node);
    }
    false
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    fn leaf_on(&self, node: NodeId) -> Option<Held> {
        let runner = self.s.runner.as_ref()?;
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, runner.mount());
        if !view.contains(node) {
            return None;
        }
        let key = crate::owned_layout::custom_leaf_key(&view, node)?;
        let occurrence = self.s.shared.leaves.lifetime(&key)?;
        let owner = runner.operation_target(node, OperationKind::Leaf)?;
        (!disabled(&view, node)).then_some(Held {
            node,
            owner,
            key,
            occurrence,
        })
    }

    fn leaf_pointer(&self, node: NodeId, button: PointerButton) -> Option<(LeafInput, Size)> {
        let (local, (width, height)) = self.input_local(node)?;
        let input = LeafInput::Pointer {
            local,
            button: button_of(button),
            modifiers: modifiers_of(self.s.modifiers.into()),
        };
        Some((input, Size { width, height }))
    }

    fn tell_leaf(&mut self, held: &Held, event: &LeafEvent, heard: &mut bool) -> bool {
        let leaves = &mut self.s.shared.leaves;
        let leaf = (leaves.lifetime(&held.key).as_ref() == Some(&held.occurrence))
            .then(|| leaves.get_mut(&held.key))
            .flatten();
        let (action, dirty) = match leaf {
            Some(leaf) => (leaf.event(event), leaf.paint_dirty()),
            None => (None, false),
        };
        let over = matches!(event.phase, LeafPhase::Cancel(_));
        let taken = action.is_some() || event.default_prevented() || event.capture_requested();
        if action.is_some() || (over && *heard) {
            *heard = true;
            if let Some(runner) = self.s.runner.as_mut() {
                runner.dispatch_operation(
                    held.owner,
                    LeafSignal {
                        key: held.key,
                        interaction: event.interaction,
                        phase: event.phase,
                        action,
                    },
                );
            }
        }
        if taken || dirty || over {
            self.after_dispatch();
        }
        taken
    }

    fn tell_leaf_once(&mut self, node: NodeId, input: LeafInput) -> bool {
        let Some(held) = self.leaf_on(node) else {
            return false;
        };
        let (_, (width, height)) = self.input_local(node).unwrap_or_default();
        let event = LeafEvent::new(
            held.occurrence.clone(),
            InteractionId::fresh(),
            LeafPhase::Commit,
            input,
            Size { width, height },
        );
        self.tell_leaf(&held, &event, &mut false)
    }

    pub(super) fn leaf_pressed(&mut self, node: NodeId, button: PointerButton) -> bool {
        self.settle_leaf_gesture();
        if self.s.leaf_gesture.is_some() {
            return true;
        }
        let Some(held) = self.leaf_on(node) else {
            return false;
        };
        let Some((input, size)) = self.leaf_pointer(node, button) else {
            return false;
        };
        let interaction = InteractionId::fresh();
        let event = LeafEvent::new(
            held.occurrence.clone(),
            interaction,
            LeafPhase::Begin,
            input.clone(),
            size,
        );
        let mut heard = false;
        if !self.tell_leaf(&held, &event, &mut heard) {
            return false;
        }
        self.s.text_drag = None;
        if let Some(runner) = self.s.runner.as_mut()
            && let Some(focus) = runner.focus_target(node)
            && runner.focus() != Some(focus)
        {
            runner.set_focus(Some(focus));
            self.after_dispatch();
        }
        if event.capture_requested() {
            self.s.leaf_gesture = Some(LeafGesture {
                held,
                interaction,
                button,
                pointer: self.s.pointer_id,
                input,
                size,
                heard,
            });
            self.settle_leaf_gesture();
        }
        true
    }

    fn sample_leaf(&mut self, phase: LeafPhase) {
        let Some(mut gesture) = self.s.leaf_gesture.take() else {
            return;
        };
        if let Some((input, size)) = self.leaf_pointer(gesture.held.node, gesture.button) {
            gesture.input = input;
            gesture.size = size;
        }
        let event = LeafEvent::new(
            gesture.held.occurrence.clone(),
            gesture.interaction,
            phase,
            gesture.input.clone(),
            gesture.size,
        );
        let held = gesture.held.clone();
        let mut heard = gesture.heard;
        self.tell_leaf(&held, &event, &mut heard);
        if phase == LeafPhase::Update {
            gesture.heard = heard;
            self.s.leaf_gesture = Some(gesture);
            self.settle_leaf_gesture();
        }
    }

    pub fn holds_pointer(&self, pointer: i32) -> bool {
        let captured = self
            .s
            .runner
            .as_ref()
            .and_then(|runner| runner.pointer_capture_owner());
        let gesture = self.s.leaf_gesture.as_ref();
        captured.is_some_and(|(id, _)| id == pointer)
            || gesture.is_some_and(|gesture| gesture.pointer == pointer)
    }

    pub(super) fn leaf_moved(&mut self) -> bool {
        let Some(gesture) = self.s.leaf_gesture.as_ref() else {
            return false;
        };
        if gesture.pointer == self.s.pointer_id {
            self.settle_leaf_gesture();
            self.sample_leaf(LeafPhase::Update);
        }
        true
    }

    pub(super) fn leaf_released(&mut self, button: PointerButton) -> bool {
        let Some(gesture) = self.s.leaf_gesture.as_ref() else {
            return false;
        };
        if gesture.pointer == self.s.pointer_id && gesture.button == button {
            self.settle_leaf_gesture();
            self.sample_leaf(LeafPhase::Commit);
        }
        true
    }

    pub(super) fn leaf_wheeled(&mut self, node: NodeId, delta: (f32, f32)) -> bool {
        let Some((local, _)) = self.input_local(node) else {
            return false;
        };
        let input = LeafInput::Wheel {
            local,
            delta,
            modifiers: modifiers_of(self.s.modifiers.into()),
        };
        self.tell_leaf_once(node, input)
    }

    pub(super) fn leaf_keyed(&mut self, event: &KeyEvent) -> bool {
        let Some(key) = key_of(&event.key) else {
            return false;
        };
        if key == LeafKey::Escape && self.cancel_leaf(CancelReason::Escape) {
            return true;
        }
        let Some(node) = self.s.runner.as_ref().and_then(|runner| runner.focus()) else {
            return false;
        };
        let modifiers = modifiers_of(event.mods);
        self.tell_leaf_once(node, LeafInput::Key { key, modifiers })
    }

    pub(crate) fn ask_leaf(
        &mut self,
        node: NodeId,
        action: accesskit::Action,
        data: Option<accesskit::ActionData>,
    ) -> bool {
        self.tell_leaf_once(node, LeafInput::Semantic { action, data })
    }

    pub(crate) fn cancel_leaf(&mut self, reason: CancelReason) -> bool {
        let Some(gesture) = self.s.leaf_gesture.take() else {
            return false;
        };
        let event = LeafEvent::new(
            gesture.held.occurrence.clone(),
            gesture.interaction,
            LeafPhase::Cancel(reason),
            gesture.input,
            gesture.size,
        );
        let mut heard = gesture.heard;
        self.tell_leaf(&gesture.held, &event, &mut heard);
        true
    }

    pub(crate) fn settle_leaf_gesture(&mut self) {
        let Some(gesture) = self.s.leaf_gesture.as_ref() else {
            return;
        };
        let held = &gesture.held;
        let lifetime = self.s.shared.leaves.lifetime(&held.key);
        let reason = if lifetime.as_ref() != Some(&held.occurrence) {
            CancelReason::Replaced
        } else {
            match self.leaf_on(held.node) {
                Some(now) if now.key == held.key && now.owner == held.owner => return,
                Some(_) => CancelReason::Replaced,
                None if self.leaf_is_shown(held.node) => CancelReason::Blocked,
                None => CancelReason::Replaced,
            }
        };
        self.cancel_leaf(reason);
    }

    fn leaf_is_shown(&self, node: NodeId) -> bool {
        self.s.runner.as_ref().is_some_and(|runner| {
            let dom = runner.dom();
            let dom = dom.borrow();
            crate::WindowDom::new(&dom, runner.mount()).contains(node)
        })
    }
}

#[cfg(test)]
mod tests;
