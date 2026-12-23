use super::*;
use crate::{
    CancelReason, InteractionId, Knob, KnobValue, LeafAction, LeafButton, LeafEvent, LeafInput,
    LeafKey, LeafModifiers, LeafPhase,
};
use accesskit::{Action, ActionData};

const BOX: Size = Size {
    width: 48.0,
    height: 48.0,
};

struct Rig {
    registry: LeafRegistry<u64>,
    interaction: InteractionId,
}

impl Rig {
    fn new() -> Self {
        let mut knob = Knob::new(BOX);
        knob.set_value(0.5);
        knob.travel = 100.0;
        let mut registry = LeafRegistry::new();
        registry.insert(1, Box::new(knob) as Box<dyn Leaf>);
        Self {
            registry,
            interaction: InteractionId::fresh(),
        }
    }

    fn send(&mut self, phase: LeafPhase, input: LeafInput) -> (Option<f32>, LeafEvent) {
        let event = LeafEvent::new(
            self.registry.lifetime(&1).unwrap(),
            self.interaction,
            phase,
            input,
            BOX,
        );
        let action = self.registry.get_mut(&1).unwrap().event(&event);
        let turned = action.map(|action| action.get::<KnobValue>().unwrap().0);
        let turned = turned.map(|value| (value * 100.0).round() / 100.0);
        (turned, event)
    }

    fn at(&mut self, phase: LeafPhase, y: f32) -> (Option<f32>, LeafEvent) {
        self.send(
            phase,
            LeafInput::Pointer {
                local: (24.0, y),
                button: LeafButton::Primary,
                modifiers: LeafModifiers::default(),
            },
        )
    }

    fn key(&mut self, key: LeafKey) -> Option<f32> {
        let modifiers = LeafModifiers::default();
        self.send(LeafPhase::Commit, LeafInput::Key { key, modifiers })
            .0
    }

    fn act(&mut self, action: Action, data: Option<ActionData>) -> Option<f32> {
        self.send(LeafPhase::Commit, LeafInput::Semantic { action, data })
            .0
    }
}

#[test]
fn a_drag_turns_the_knob_and_a_cancel_puts_it_back() {
    let mut rig = Rig::new();
    let (turned, event) = rig.at(LeafPhase::Begin, 40.0);
    assert_eq!(turned, None);
    assert!(event.capture_requested());
    assert_eq!(rig.at(LeafPhase::Update, 20.0).0, Some(0.7));
    assert_eq!(rig.at(LeafPhase::Commit, 10.0).0, Some(0.8));
    assert_eq!(rig.at(LeafPhase::Update, 0.0).0, None, "the drag is over");

    rig.at(LeafPhase::Begin, 40.0);
    assert_eq!(rig.at(LeafPhase::Update, 60.0).0, Some(0.6));
    let cancel = LeafPhase::Cancel(CancelReason::CaptureLost);
    assert_eq!(rig.at(cancel, 60.0).0, Some(0.8));
    assert_eq!(rig.at(cancel, 60.0).0, None);
}

#[test]
fn keys_and_a_reader_turn_it_without_a_pointer() {
    let mut rig = Rig::new();
    assert_eq!(rig.key(LeafKey::Up), Some(0.51));
    assert_eq!(rig.key(LeafKey::PageDown), Some(0.41));
    assert_eq!(rig.key(LeafKey::End), Some(1.0));
    assert_eq!(rig.key(LeafKey::Right), Some(1.0));
    assert_eq!(rig.key(LeafKey::Home), Some(0.0));
    assert_eq!(rig.key(LeafKey::Escape), None);
    let quarter = Some(ActionData::NumericValue(0.25));
    assert_eq!(rig.act(Action::SetValue, quarter), Some(0.25));
    assert_eq!(rig.act(Action::Increment, None), Some(0.26));
    assert_eq!(rig.act(Action::Decrement, None), Some(0.25));
    assert_eq!(rig.act(Action::Click, None), None);
}

#[test]
fn a_leaf_is_read_again_from_the_node_it_last_described() {
    let mut registry = LeafRegistry::new();
    registry.insert(1u64, Box::new(Knob::new(BOX)) as Box<dyn Leaf>);
    registry.insert(0, Box::new(Knob::new(BOX)) as Box<dyn Leaf>);
    let unread = registry.descriptions();
    assert_eq!(
        unread.iter().map(|said| said.key).collect::<Vec<_>>(),
        [0, 1]
    );
    assert!(unread.iter().all(|said| said.node.is_none()));

    let mut node = accesskit::Node::new(accesskit::Role::Unknown);
    node.set_label("Gain");
    assert!(registry.describe(&1, &mut node));
    assert!(!registry.describe(&9, &mut node));
    let said = registry.descriptions();
    assert_eq!(said[1].node.as_ref(), Some(&node));
    assert_eq!(registry.descriptions(), said);
    registry.get_mut_as::<Knob>(&1).unwrap().set_value(0.5);
    let turned = registry.descriptions();
    assert_ne!(turned, said);
    let turned = turned[1].node.as_ref().unwrap();
    assert_eq!(turned.numeric_value(), Some(0.5));
    assert_eq!(turned.label(), Some("Gain"));
}

#[test]
fn an_action_is_typed_and_prints_only_its_type() {
    struct Pitch(&'static str);
    let action = LeafAction::new(Pitch("C sharp"));
    assert_eq!(action.get::<Pitch>().unwrap().0, "C sharp");
    assert!(action.get::<KnobValue>().is_none());
    let printed = format!("{action:?}");
    assert!(printed.contains("Pitch") && !printed.contains("sharp"));
}

#[test]
fn a_forwarded_event_carries_requests_back() {
    let mut rig = Rig::new();
    let (_, event) = rig.at(LeafPhase::Begin, 0.0);
    let mut inner = event.clone();
    inner.size.width = 1.0;
    assert!(!event.default_prevented());
    inner.prevent_default();
    assert!(event.default_prevented());
    assert_ne!(InteractionId::fresh(), InteractionId::fresh());
}
