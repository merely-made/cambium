//! How a leaf hears the pointer, keys and assistive requests, for any host that shows leaves.

use genet_scripted_dom::NodeId;
use layout_dom_api::{LayoutDom, LocalName, Namespace, NodeKind};
use sprigging::{
    CancelReason, InteractionId, LeafAction, LeafButton, LeafEvent, LeafInput, LeafKey,
    LeafLifetime, LeafModifiers, LeafPhase, LeafRegistry, Size,
};

use crate::{DISABLED_ATTRIBUTE, Key, KeyEvent, LeafSignal, NamedKey, PointerButton};

/// One leaf on show, and the element that hears its actions.
#[derive(Clone, Debug, PartialEq)]
pub struct LeafTarget {
    pub node: NodeId,
    pub owner: NodeId,
    pub key: u64,
    pub occurrence: LeafLifetime,
}

/// A leaf's hold on the pointer.
pub struct LeafGesture {
    held: LeafTarget,
    interaction: InteractionId,
    button: PointerButton,
    pointer: i32,
    input: LeafInput,
    size: Size,
    heard: bool,
}

impl LeafGesture {
    pub fn pointer(&self) -> i32 {
        self.pointer
    }

    pub fn node(&self) -> NodeId {
        self.held.node
    }
}

/// The pointer's place in the leaf's own box, and that box's size.
pub type LeafPlace = ((f32, f32), (f32, f32));

pub fn leaf_button(button: PointerButton) -> LeafButton {
    match button {
        PointerButton::Primary => LeafButton::Primary,
        PointerButton::Secondary => LeafButton::Secondary,
        PointerButton::Auxiliary => LeafButton::Auxiliary,
    }
}

pub fn leaf_modifiers(modifiers: crate::Modifiers) -> LeafModifiers {
    LeafModifiers {
        shift: modifiers.shift,
        ctrl: modifiers.ctrl,
        alt: modifiers.alt,
        meta: modifiers.meta,
    }
}

/// `None` for the keys a leaf never hears.
pub fn leaf_key(key: &Key) -> Option<LeafKey> {
    Some(match key {
        Key::Character(text) => LeafKey::Character(text.clone()),
        Key::Composition(_) => return None,
        Key::Named(named) => match named {
            NamedKey::ArrowLeft => LeafKey::Left,
            NamedKey::ArrowRight => LeafKey::Right,
            NamedKey::ArrowUp => LeafKey::Up,
            NamedKey::ArrowDown => LeafKey::Down,
            NamedKey::Home => LeafKey::Home,
            NamedKey::End => LeafKey::End,
            NamedKey::PageUp => LeafKey::PageUp,
            NamedKey::PageDown => LeafKey::PageDown,
            NamedKey::Enter => LeafKey::Enter,
            NamedKey::Space => LeafKey::Space,
            NamedKey::Escape => LeafKey::Escape,
            NamedKey::Delete => LeafKey::Delete,
            NamedKey::Backspace => LeafKey::Backspace,
            NamedKey::Tab
            | NamedKey::F2
            | NamedKey::F10
            | NamedKey::Insert
            | NamedKey::ContextMenu
            | NamedKey::Alt
            | NamedKey::Other => return None,
        },
    })
}

/// Whether an element, or anything around it, is disabled.
pub fn is_disabled<D: LayoutDom<NodeId = NodeId>>(dom: &D, node: NodeId) -> bool {
    let says = |node, name: &str| dom.attribute(node, &Namespace::default(), &name.into());
    let mut at = Some(node);
    while let Some(node) = at {
        if says(node, DISABLED_ATTRIBUTE).is_some() || says(node, "aria-disabled") == Some("true") {
            return true;
        }
        at = dom.parent(node);
    }
    false
}

pub fn is_custom_leaf<D: LayoutDom<NodeId = NodeId>>(dom: &D, node: NodeId) -> bool {
    dom.kind(node) == NodeKind::Element
        && dom
            .element_name(node)
            .is_some_and(|name| matches!(name.local.as_ref(), "custom-leaf" | "chisel-leaf"))
}

pub fn custom_leaf_key<D: LayoutDom<NodeId = NodeId>>(dom: &D, node: NodeId) -> Option<u64> {
    if !is_custom_leaf(dom, node) {
        return None;
    }
    dom.attribute(node, &Namespace::default(), &LocalName::from("key"))?
        .parse()
        .ok()
}

/// The leaf at a node, when it can be used. `owner_of` finds the element that hears it.
pub fn leaf_target<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    leaves: &LeafRegistry<u64>,
    node: NodeId,
    owner_of: impl FnOnce(NodeId) -> Option<NodeId>,
) -> Option<LeafTarget> {
    let key = custom_leaf_key(dom, node)?;
    let occurrence = leaves.lifetime(&key)?;
    let owner = owner_of(node)?;
    (!is_disabled(dom, node)).then_some(LeafTarget {
        node,
        owner,
        key,
        occurrence,
    })
}

pub trait LeafHost {
    fn leaf_gesture(&mut self) -> &mut Option<LeafGesture>;

    /// See [`leaf_target`].
    fn leaf_on(&self, node: NodeId) -> Option<LeafTarget>;

    fn leaf_is_shown(&self, node: NodeId) -> bool;

    fn leaf_registry(&mut self) -> &mut LeafRegistry<u64>;

    fn leaf_signal(&mut self, target: &LeafTarget, signal: LeafSignal);

    /// A press the leaf took still moves the focus.
    fn leaf_focused_by_press(&mut self, node: NodeId);

    /// The leaf took something, wants painting or lost the pointer.
    fn leaf_changed(&mut self);

    fn tell_leaf(&mut self, held: &LeafTarget, event: &LeafEvent, heard: &mut bool) -> bool {
        let leaves = self.leaf_registry();
        let leaf = (leaves.lifetime(&held.key).as_ref() == Some(&held.occurrence))
            .then(|| leaves.get_mut(&held.key))
            .flatten();
        let (action, dirty): (Option<LeafAction>, bool) = match leaf {
            Some(leaf) => (leaf.event(event), leaf.paint_dirty()),
            None => (None, false),
        };
        let over = matches!(event.phase, LeafPhase::Cancel(_));
        let taken = action.is_some() || event.default_prevented() || event.capture_requested();
        if action.is_some() || (over && *heard) {
            *heard = true;
            self.leaf_signal(
                held,
                LeafSignal {
                    key: held.key,
                    interaction: event.interaction,
                    phase: event.phase,
                    action,
                },
            );
        }
        if taken || dirty || over {
            self.leaf_changed();
        }
        taken
    }

    /// A wheel turn, a key or an assistive request: one event with no gesture around it.
    fn tell_leaf_once(&mut self, node: NodeId, input: LeafInput, size: Size) -> bool {
        let Some(held) = self.leaf_on(node) else {
            return false;
        };
        let event = LeafEvent::new(
            held.occurrence.clone(),
            InteractionId::fresh(),
            LeafPhase::Commit,
            input,
            size,
        );
        self.tell_leaf(&held, &event, &mut false)
    }

    fn press_leaf(
        &mut self,
        node: NodeId,
        pointer: i32,
        button: PointerButton,
        modifiers: LeafModifiers,
        place: Option<LeafPlace>,
    ) -> bool {
        self.settle_leaf();
        if self.leaf_gesture().is_some() {
            return true;
        }
        let Some((held, (local, (width, height)))) = self.leaf_on(node).zip(place) else {
            return false;
        };
        let input = LeafInput::Pointer {
            local,
            button: leaf_button(button),
            modifiers,
        };
        let size = Size { width, height };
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
        self.leaf_focused_by_press(node);
        if event.capture_requested() {
            *self.leaf_gesture() = Some(LeafGesture {
                held,
                interaction,
                button,
                pointer,
                input,
                size,
                heard,
            });
            self.settle_leaf();
        }
        true
    }

    /// `Update` for a move, `Commit` for the release. Without a place the last one stands.
    fn sample_leaf(
        &mut self,
        phase: LeafPhase,
        modifiers: LeafModifiers,
        place: Option<LeafPlace>,
    ) {
        let Some(mut gesture) = self.leaf_gesture().take() else {
            return;
        };
        if let Some((local, (width, height))) = place {
            gesture.input = LeafInput::Pointer {
                local,
                button: leaf_button(gesture.button),
                modifiers,
            };
            gesture.size = Size { width, height };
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
            *self.leaf_gesture() = Some(gesture);
            self.settle_leaf();
        }
    }

    /// Whether a leaf holds some pointer, which then goes nowhere else.
    fn move_leaf(
        &mut self,
        pointer: i32,
        modifiers: LeafModifiers,
        place: Option<LeafPlace>,
    ) -> bool {
        let Some(held) = self.leaf_gesture().as_ref().map(LeafGesture::pointer) else {
            return false;
        };
        if held == pointer {
            self.settle_leaf();
            self.sample_leaf(LeafPhase::Update, modifiers, place);
        }
        true
    }

    fn release_leaf(
        &mut self,
        pointer: i32,
        button: PointerButton,
        modifiers: LeafModifiers,
        place: Option<LeafPlace>,
    ) -> bool {
        let Some(gesture) = self.leaf_gesture() else {
            return false;
        };
        if gesture.pointer == pointer && gesture.button == button {
            self.settle_leaf();
            self.sample_leaf(LeafPhase::Commit, modifiers, place);
        }
        true
    }

    /// Escape first ends a drag; any other key goes to the leaf that has the focus.
    fn key_leaf(&mut self, focus: Option<NodeId>, event: &KeyEvent, size: Size) -> bool {
        let Some(key) = leaf_key(&event.key) else {
            return false;
        };
        if key == LeafKey::Escape && self.cancel_leaf(CancelReason::Escape) {
            return true;
        }
        let modifiers = leaf_modifiers(event.mods);
        focus.is_some_and(|node| self.tell_leaf_once(node, LeafInput::Key { key, modifiers }, size))
    }

    fn cancel_leaf(&mut self, reason: CancelReason) -> bool {
        let Some(gesture) = self.leaf_gesture().take() else {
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

    /// Ends the drag if its leaf was replaced, removed or disabled since.
    fn settle_leaf(&mut self) {
        let Some(held) = self
            .leaf_gesture()
            .as_ref()
            .map(|gesture| gesture.held.clone())
        else {
            return;
        };
        let lifetime = self.leaf_registry().lifetime(&held.key);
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
}
