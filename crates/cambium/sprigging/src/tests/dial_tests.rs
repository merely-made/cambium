use super::*;
use crate::{
    CancelReason, Dial, DialTurn, InteractionId, LeafButton, LeafEvent, LeafInput, LeafKey,
    LeafModifiers, LeafPhase,
};
use accesskit::{Action, ActionData};

const BOX: Size = Size {
    width: 100.0,
    height: 100.0,
};

struct Rig(LeafRegistry<u64>);

impl Rig {
    /// Five stops, so each is 67.5 degrees from the next.
    fn at(value: f64) -> Self {
        let mut dial = Dial::new(vec![25.0, 50.0, 100.0, 200.0, 500.0], BOX);
        dial.set_reading(value, None);
        let mut registry = LeafRegistry::new();
        registry.insert(1, Box::new(dial) as Box<dyn Leaf>);
        Self(registry)
    }

    fn dial(&mut self) -> &mut Dial {
        self.0.get_mut_as::<Dial>(&1).unwrap()
    }

    fn send(&mut self, phase: LeafPhase, input: LeafInput) -> Option<DialTurn> {
        let event = LeafEvent::new(
            self.0.lifetime(&1).unwrap(),
            InteractionId::fresh(),
            phase,
            input,
            BOX,
        );
        let said = self.0.get_mut(&1).unwrap().event(&event)?;
        Some(*said.get::<DialTurn>().unwrap())
    }

    /// Degrees clockwise from the top.
    fn drag(&mut self, phase: LeafPhase, degrees: f32) -> Option<DialTurn> {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let local = (50.0 + 40.0 * sin, 50.0 - 40.0 * cos);
        self.point(phase, local)
    }

    fn point(&mut self, phase: LeafPhase, local: (f32, f32)) -> Option<DialTurn> {
        self.send(
            phase,
            LeafInput::Pointer {
                local,
                button: LeafButton::Primary,
                modifiers: LeafModifiers::default(),
            },
        )
    }

    fn key(&mut self, key: LeafKey, modifiers: LeafModifiers) -> Option<DialTurn> {
        self.send(LeafPhase::Commit, LeafInput::Key { key, modifiers })
    }

    fn ask(&mut self, action: Action, data: Option<ActionData>) -> Option<DialTurn> {
        self.send(LeafPhase::Commit, LeafInput::Semantic { action, data })
    }

    fn node(&self) -> accesskit::Node {
        let mut node = accesskit::Node::new(accesskit::Role::GenericContainer);
        self.0.get(&1).unwrap().accessibility(&mut node);
        node
    }
}

#[test]
fn a_drag_across_stops_shows_each_and_asks_for_the_last() {
    let mut rig = Rig::at(100.0);
    assert_eq!(rig.drag(LeafPhase::Begin, 0.0), Some(DialTurn::Held));
    assert_eq!(rig.drag(LeafPhase::Update, 20.0), None);
    assert_eq!(rig.drag(LeafPhase::Update, 60.0), Some(DialTurn::To(3)));
    assert_eq!(rig.drag(LeafPhase::Update, 70.0), None, "still the same stop");
    assert_eq!(rig.drag(LeafPhase::Update, 130.0), Some(DialTurn::To(4)));
    assert_eq!(rig.dial().preview(), Some(4));
    assert_eq!(rig.node().numeric_value(), Some(500.0));
    assert_eq!(rig.drag(LeafPhase::Commit, 130.0), Some(DialTurn::To(4)));
    assert_eq!(rig.dial().preview(), None);
    assert_eq!(rig.drag(LeafPhase::Update, 0.0), None, "the drag is over");
}

#[test]
fn the_dial_stops_at_its_ends_and_does_not_jump_across_the_gap() {
    let mut rig = Rig::at(200.0);
    rig.drag(LeafPhase::Begin, 67.5);
    for degrees in [130.0, 180.0, 230.0] {
        rig.drag(LeafPhase::Update, degrees);
        assert_eq!(rig.dial().preview(), Some(4), "at {degrees} degrees");
    }
    assert_eq!(rig.drag(LeafPhase::Commit, 230.0), Some(DialTurn::To(4)));
}

#[test]
fn a_press_alone_asks_for_nothing_and_a_cancel_drops_the_preview() {
    let mut rig = Rig::at(1200.0);
    rig.drag(LeafPhase::Begin, 90.0);
    assert_eq!(rig.drag(LeafPhase::Commit, 90.0), Some(DialTurn::Unmoved));

    rig.drag(LeafPhase::Begin, 0.0);
    rig.drag(LeafPhase::Update, -70.0);
    assert_eq!(rig.dial().preview(), Some(3));
    let cancel = LeafPhase::Cancel(CancelReason::CaptureLost);
    assert_eq!(rig.drag(cancel, -70.0), None);
    assert_eq!(rig.dial().preview(), None);
}

#[test]
fn going_back_to_the_start_still_asks_for_that_stop() {
    let mut rig = Rig::at(100.0);
    rig.drag(LeafPhase::Begin, 0.0);
    rig.drag(LeafPhase::Update, 70.0);
    assert_eq!(rig.drag(LeafPhase::Update, 0.0), Some(DialTurn::To(2)));
    assert_eq!(rig.drag(LeafPhase::Commit, 0.0), Some(DialTurn::To(2)));
}

#[test]
fn the_centre_of_the_dial_does_not_turn_it() {
    let mut rig = Rig::at(100.0);
    rig.drag(LeafPhase::Begin, 0.0);
    assert_eq!(rig.point(LeafPhase::Update, (50.0, 55.0)), None);
    assert_eq!(rig.point(LeafPhase::Commit, (45.0, 50.0)), Some(DialTurn::Unmoved));
}

#[test]
fn keys_and_requests_step_without_a_drag() {
    let mut rig = Rig::at(100.0);
    let plain = LeafModifiers::default();
    assert_eq!(rig.key(LeafKey::Up, plain), Some(DialTurn::Up));
    assert_eq!(rig.key(LeafKey::Left, plain), Some(DialTurn::Down));
    assert_eq!(rig.key(LeafKey::PageUp, plain), Some(DialTurn::To(4)));
    assert_eq!(rig.key(LeafKey::Home, plain), Some(DialTurn::To(0)));
    assert_eq!(rig.key(LeafKey::Enter, plain), None);
    let ctrl = LeafModifiers {
        ctrl: true,
        ..plain
    };
    assert_eq!(rig.key(LeafKey::Home, ctrl), None);
    assert_eq!(rig.ask(Action::Increment, None), Some(DialTurn::Up));
    assert_eq!(rig.ask(Action::Decrement, None), Some(DialTurn::Down));
    let near = Some(ActionData::NumericValue(190.0));
    assert_eq!(rig.ask(Action::SetValue, near), Some(DialTurn::To(3)));
    assert_eq!(rig.ask(Action::Click, None), None);

    rig.drag(LeafPhase::Begin, 0.0);
    assert_eq!(rig.key(LeafKey::Up, plain), None, "one adjustment at a time");
    assert_eq!(rig.ask(Action::Increment, None), None);
}

#[test]
fn a_value_past_the_end_keeps_its_number_in_words() {
    let mut rig = Rig::at(1200.0);
    rig.dial().set_text("1200% requested, 500% applied");
    let node = rig.node();
    assert_eq!(node.role(), accesskit::Role::Slider);
    assert_eq!(node.numeric_value(), Some(500.0));
    assert_eq!(node.value(), Some("1200% requested, 500% applied"));
    assert!(node.supports_action(Action::Increment));
    assert!(node.supports_action(Action::Decrement));
}

#[test]
fn it_paints_again_only_when_what_it_shows_changes() {
    let mut rig = Rig::at(100.0);
    let mut out = RenderedLeaves::new();
    let paint = |rig: &mut Rig, out: &mut _| rig.0.render_into(|_| Some(BOX), out);
    assert_eq!(paint(&mut rig, &mut out), 1);
    assert!(out.refused().is_empty());
    rig.dial().set_reading(100.0, None);
    assert_eq!(paint(&mut rig, &mut out), 0);
    rig.dial().set_reading(100.0, Some(100.0));
    assert_eq!(paint(&mut rig, &mut out), 1);
}
