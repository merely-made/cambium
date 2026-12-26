//! Whether a person is shown what has the focus, which is what `:focus-visible` matches.
use super::*;

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    /// Whether what has the focus shows it: after a key or a request, and always where text is
    /// typed, but not after a press.
    pub(crate) fn focus_shows(&self) -> bool {
        self.focus.is_some() && self.focus_cue.shows()
    }

    pub(super) fn note_key_for_focus(&mut self, event: &KeyEvent) {
        let alone = matches!(event.key, Key::Named(NamedKey::Alt | NamedKey::Other));
        if !alone && !event.is_shortcut() {
            self.show_focus();
        }
    }

    /// What has the focus shows it, and so does what gets it next, until something is pressed.
    pub(crate) fn show_focus(&mut self) {
        self.focus_cue.key();
    }

    /// `self.focus` is another element than it was.
    pub(super) fn focus_is_new(&mut self) {
        if self.at_keys {
            self.show_focus();
        }
        let takes_text = self.focus.is_some_and(|node| {
            let dom = self.dom.borrow();
            attr(&dom, node, "data-cambium-text-value").is_some()
        });
        self.focus_cue.moved(takes_text, None);
    }
}

#[cfg(test)]
#[path = "focus_cue_tests.rs"]
mod tests;
