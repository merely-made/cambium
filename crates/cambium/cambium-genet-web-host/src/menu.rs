use std::cell::Cell;
use std::rc::Rc;

const FOLLOWS_WITHIN_MS: f64 = 2_000.0;

#[derive(Clone, Default)]
pub(crate) struct MenuGate(Rc<Cell<Option<(bool, f64)>>>);

impl MenuGate {
    pub fn opened(&self, taken: bool, at: f64) {
        self.0.set(Some((taken, at)));
    }

    pub fn reset(&self) {
        self.0.set(None);
    }

    pub fn follow(&self, at: f64) -> Option<bool> {
        let (taken, opened) = self.0.take()?;
        (at - opened <= FOLLOWS_WITHIN_MS).then_some(taken)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_press_answers_only_the_menu_event_that_follows_it() {
        let gate = MenuGate::default();
        assert_eq!(gate.follow(10.0), None, "nothing was pressed");
        gate.opened(true, 100.0);
        assert_eq!(gate.follow(180.0), Some(true));
        assert_eq!(gate.follow(181.0), None, "a second event asks for itself");
        gate.opened(false, 200.0);
        assert_eq!(gate.follow(5_000.0), None, "too late to belong together");
        gate.opened(true, 6_000.0);
        gate.reset();
        assert_eq!(gate.follow(6_001.0), None);
    }
}
