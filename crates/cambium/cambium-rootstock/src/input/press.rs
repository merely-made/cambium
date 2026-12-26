//! A press of the primary button, and the click that comes when it is let go.
use super::*;

/// What was pressed, for as long as the button is held.
pub(crate) struct Pressed {
    pointer: i32,
    at: (f32, f32),
    /// How far from there the pointer can go and still click. Anywhere, if this is None.
    within: Option<f32>,
    /// The pressed element and all that holds it, from inside out.
    path: Vec<NodeId>,
    /// What would have heard the click when the button went down.
    hears: Option<NodeId>,
    /// How to place the caret, if only the click makes a field of what was pressed.
    caret: Option<(PressUnit, Option<(NodeId, CaretSelection)>)>,
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// Presses what the pointer is on and lets go at once.
    pub fn click(&mut self) {
        self.press();
        self.release();
    }

    /// Presses what the pointer is on. The click comes with [`Self::release`], if the pointer is
    /// then still on it.
    pub fn press(&mut self) {
        self.press_again(1);
    }

    /// A press that is the `count`th of several in one place, as `PressCadence` counts them.
    pub fn press_again(&mut self, count: u8) {
        self.s.touch.clear_inertia();
        self.s.text_drag = None;
        self.s.pressed = None;
        self.finish_composition_at_press();
        if self.press_scrollbar() {
            return;
        }
        let Some(node) = self.hit_at_cursor() else {
            return;
        };
        if !self.producer_admits_pointer(node) {
            return;
        }
        if self.leaf_pressed(node, PointerButton::Primary) {
            return;
        }
        if self.input_local(node).is_none() {
            return;
        }
        let path = self.path_from(node);
        let before = self.focused_text_selection();
        let (hears, target) = {
            let Some(runner) = self.s.runner.as_mut() else {
                return;
            };
            let hears = runner.click_target(node);
            runner.dispatch_press(node);
            (hears, runner.pointer_target(node))
        };
        let mut prevented = false;
        if let Some(target) = target
            && let Some((local, size)) = self.input_local(target)
            && let Some(runner) = self.s.runner.as_mut()
        {
            runner.dispatch_pointer_down(
                node,
                PointerEvent::new(PointerPhase::Down, local, size)
                    .with_pointer_id(self.s.pointer_id)
                    .with_modifiers(self.s.modifiers.into()),
            );
            prevented = runner.default_prevented();
        }
        let unit = match count {
            0 | 1 => PressUnit::Place,
            2 => PressUnit::Word,
            _ => PressUnit::Paragraph,
        };
        let placed = prevented || self.focused_text_is_on(&path);
        if placed && !prevented {
            self.place_caret_at_cursor(unit, before);
        }
        self.s.pressed = Some(Pressed {
            pointer: self.s.pointer_id,
            at: self.s.cursor,
            within: None,
            path,
            hears,
            caret: (!placed).then_some((unit, before)),
        });
        self.after_dispatch();
    }

    pub fn release(&mut self) {
        self.release_button(PointerButton::Primary);
    }

    pub fn release_button(&mut self, button: PointerButton) {
        self.let_go(button);
        if self.s.pointer == PointerPlace::Outside {
            self.follow_pointer();
        }
    }

    /// No click follows the press that is held now.
    pub fn call_off_click(&mut self) {
        self.s.pressed = None;
    }

    /// No click follows the press that is held now if the pointer gets further than this from
    /// where it began. For a finger, which moves a page the same way.
    pub fn click_only_within(&mut self, reach: f32) {
        if let Some(pressed) = self.s.pressed.as_mut() {
            pressed.within = Some(reach);
        }
    }

    pub(super) fn follow_press(&mut self) {
        let (x, y) = self.s.cursor;
        self.s.pressed.take_if(|pressed| {
            let (from_x, from_y) = pressed.at;
            let gone = (x - from_x).hypot(y - from_y);
            pressed.within.is_some_and(|within| gone > within)
        });
    }

    fn let_go(&mut self, button: PointerButton) {
        if button == PointerButton::Primary && self.release_scrollbar() {
            return;
        }
        if self.leaf_released(button) {
            return;
        }
        let pointer = self.s.pointer_id;
        let pressed = self
            .s
            .pressed
            .take_if(|pressed| button == PointerButton::Primary && pressed.pointer == pointer);
        // What the pointer is on, before anyone hears that the button was let go.
        let under = pressed.as_ref().map(|pressed| self.still_on(pressed));
        let capture = self
            .s
            .runner
            .as_ref()
            .and_then(|runner| runner.pointer_capture());
        let mut taken = false;
        if let Some(target) = capture
            && let Some((local, size)) = self.input_local(target)
        {
            if let Some(runner) = self.s.runner.as_mut() {
                runner.dispatch_pointer_up(
                    PointerEvent::new(PointerPhase::Up, local, size)
                        .with_button(button)
                        .with_pointer_id(pointer)
                        .with_modifiers(self.s.modifiers.into()),
                );
                taken = runner.default_prevented();
            }
            self.after_dispatch();
        }
        self.s.text_drag = None;
        if let Some((pressed, under)) = pressed.zip(under)
            && !taken
        {
            self.click_after(pressed, under);
        }
    }

    /// What holds both the pressed element and the one under the pointer now, from inside out.
    fn still_on(&self, pressed: &Pressed) -> Vec<NodeId> {
        let (x, y) = self.s.cursor;
        if self.s.pointer == PointerPlace::Outside {
            return Vec::new();
        }
        // The press itself can have replaced the element, and nothing newer is on screen yet.
        if self
            .shown_at(x, y)
            .is_some_and(|node| node == pressed.path[0])
        {
            return pressed.path.clone();
        }
        let under = self.hit_at(x, y).map(|node| self.path_from(node));
        let under = under.unwrap_or_default().into_iter();
        under.filter(|node| pressed.path.contains(node)).collect()
    }

    fn click_after(&mut self, pressed: Pressed, under: Vec<NodeId>) {
        let Some(runner) = self.s.runner.as_ref() else {
            return;
        };
        let target = {
            let dom = runner.dom();
            let dom = dom.borrow();
            let view = crate::WindowDom::new(&dom, runner.mount());
            // What is gone does not leave its click to what lay around it.
            let gone = pressed.hears.is_some_and(|node| !view.contains(node));
            let mut under = under.into_iter().filter(|_| !gone);
            under.find(|node| view.contains(*node))
        };
        let Some(target) = target else {
            return;
        };
        let Some((local, _)) = self.input_local(target) else {
            return;
        };
        let Some(runner) = self.s.runner.as_mut() else {
            return;
        };
        runner.dispatch_click_after_press(
            target,
            PointerClick::at(local).with_modifiers(self.s.modifiers.into()),
        );
        let prevented = runner.default_prevented();
        if let Some((unit, before)) = pressed.caret
            && !prevented
            && self.focused_text_is_on(&pressed.path)
        {
            self.place_caret_at_cursor(unit, before);
            self.s.text_drag = None;
        }
        self.after_dispatch();
    }

    pub(super) fn holds_press(&self, pointer: i32) -> bool {
        let pressed = self.s.pressed.as_ref();
        pressed.is_some_and(|pressed| pressed.pointer == pointer)
    }
}

#[cfg(test)]
mod tests;
