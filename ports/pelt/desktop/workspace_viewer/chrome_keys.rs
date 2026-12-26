//! Where the keyboard is: in the page, or in the window's own controls.

use super::*;
use crate::frisket_surface::keys::{ChromeKey, is_field};

const ADDRESS: FrisketA11yTarget = FrisketA11yTarget::ChromeAction(ChromeAction::Address);

fn modifiers_of(held: SessionModifiers) -> cambium::Modifiers {
    cambium::Modifiers {
        shift: held.shift,
        ctrl: held.control,
        alt: held.alt,
        meta: held.meta,
    }
}

/// Whether a press on it belongs to the Appearance drawer, which stays open then.
pub(super) fn is_of_the_drawer(action: ChromeAction) -> bool {
    matches!(
        action,
        ChromeAction::ToggleAppearance
            | ChromeAction::ChooseTheme(_)
            | ChromeAction::ChooseSavedTheme(_)
            | ChromeAction::ChooseThemeMode(_)
            | ChromeAction::SchemeBySystem
            | ChromeAction::ChooseSetting { .. }
            | ChromeAction::EditThemes
    ) || controls::is_controls_action(action)
}

/// Where the focus goes when the control that had it is gone: to the button that opened the menu
/// or the drawer it was in, and from the panes to the open tab.
fn way_back(from: &FrisketA11yTarget, open: Option<TileId>) -> Option<FrisketA11yTarget> {
    let FrisketA11yTarget::ChromeAction(action) = from else {
        return open.map(FrisketA11yTarget::Tab);
    };
    let button = match action {
        ChromeAction::ChooseEngine(_) => ChromeAction::ToggleEngineMenu,
        ChromeAction::MovePane(_) => ChromeAction::TogglePaneMenu,
        action if is_of_the_drawer(*action) => ChromeAction::ToggleAppearance,
        _ => return None,
    };
    Some(FrisketA11yTarget::ChromeAction(button))
}

impl WorkspaceApp {
    /// Answers a key while the window's own controls have the focus, and F6, which leads to them.
    /// Says whether it was for them.
    pub(super) fn walk_chrome(&mut self, key: &Key, state: ElementState) -> bool {
        if navigation_command(key, state, self.modifiers).is_some() {
            return false;
        }
        let at = self.accessibility.frisket_focus().cloned();
        let pressed = state == ElementState::Pressed;
        let modifiers = modifiers_of(self.modifiers);
        match self.frisket.key(at.as_ref(), key, pressed, modifiers) {
            ChromeKey::Page => return false,
            ChromeKey::Nothing => {},
            ChromeKey::Field => self.type_in_field(at, key, state),
            ChromeKey::Go(target) => self.focus_chrome(target),
            ChromeKey::GoAndPress(target) => {
                self.focus_chrome(target.clone());
                self.press_chrome(target);
            },
            ChromeKey::Press(target) => {
                self.press_chrome(target);
                self.enter_open_menu();
            },
            ChromeKey::Menu(tile) => self.open_tab_menu(tile),
            ChromeKey::Panes(events, focus) => {
                for event in events {
                    self.apply_tile_event(event, None);
                }
                self.tell_the_page(false);
                if let Some(focus) = focus {
                    self.accessibility
                        .set_focus(WorkspaceA11yFocus::Frisket(focus));
                }
            },
            ChromeKey::Back(from) => self.step_back_in_chrome(&from),
            ChromeKey::Leave => self.leave_chrome(),
        }
        true
    }

    /// Whether holding this key down would press a button of the window again and again.
    pub(super) fn presses_chrome(&self, key: &Key) -> bool {
        let is_press = matches!(key, Key::Named(NamedKey::Enter))
            || matches!(key, Key::Character(text) if text.as_str() == " ");
        let focus = self.accessibility.frisket_focus();
        is_press && focus.is_some_and(|at| !is_field(at))
    }

    /// Goes on in the Tab order when the page has nothing that takes the focus.
    pub(super) fn enter_chrome(&mut self) -> bool {
        let first = self.frisket.first_stop(self.modifiers.shift);
        let found = first.is_some();
        if let Some(first) = first {
            self.focus_chrome(first);
        }
        found
    }

    /// Gives the focus to one of the window's own controls. A field is ready to type in then.
    pub(super) fn focus_chrome(&mut self, target: FrisketA11yTarget) {
        if self.accessibility.frisket_focus().is_none() {
            self.tell_the_page(false);
        }
        let action = match &target {
            FrisketA11yTarget::ChromeAction(action) => Some(*action),
            _ => None,
        };
        if !matches!(
            action,
            Some(ChromeAction::ChooseEngine(_) | ChromeAction::MovePane(_))
        ) {
            self.clear_chrome_menu();
        }
        if target != ADDRESS {
            self.clear_chrome_address();
        }
        if !action.is_some_and(controls::is_controls_action) {
            self.blur_controls();
        }
        match action {
            Some(ChromeAction::Address) => self.begin_address_edit(),
            Some(action) if is_field(&target) => {
                self.apply_controls_action(action);
            },
            _ => {},
        }
        self.accessibility
            .set_focus(WorkspaceA11yFocus::Frisket(target));
    }

    /// Gives the keyboard back to the page, and closes the menu that it was in.
    pub(super) fn leave_chrome(&mut self) {
        if self.give_back_the_keyboard() {
            self.clear_chrome_menu();
        }
    }

    fn give_back_the_keyboard(&mut self) -> bool {
        let had_it = self.accessibility.leave_frisket();
        if had_it {
            self.clear_chrome_address();
            self.blur_controls();
            self.tell_the_page(true);
        }
        had_it
    }

    /// The page shows its caret and its focus only while it has the keyboard.
    pub(super) fn tell_the_page(&mut self, focused: bool) {
        let effect = self.workspace.input(SessionInput::Focus(focused));
        self.apply_effect(effect);
    }

    /// Does what a press on one of the window's own controls does.
    pub(super) fn press_chrome(&mut self, target: FrisketA11yTarget) -> bool {
        let event = match target {
            FrisketA11yTarget::ChromeAction(action) => return self.apply_chrome_action(action),
            FrisketA11yTarget::Close(tile) => TileEvent::Closed(tile),
            FrisketA11yTarget::Tab(tile) => TileEvent::Activated(tile),
            FrisketA11yTarget::Divider(_) => return false,
        };
        self.clear_chrome_address();
        self.clear_chrome_menu();
        self.clear_chrome_appearance();
        self.apply_tile_event(event, None)
    }

    /// Moves a divider one step, as its arrow keys do.
    pub(super) fn step_divider(&mut self, at: cambium::DividerTarget, further: bool) -> bool {
        let is_row = self.workspace.tree().axis_at(&at.path) == Some(SplitAxis::Row);
        let key = match (is_row, further) {
            (true, true) => cambium::NamedKey::ArrowRight,
            (true, false) => cambium::NamedKey::ArrowLeft,
            (false, true) => cambium::NamedKey::ArrowDown,
            (false, false) => cambium::NamedKey::ArrowUp,
        };
        let key = cambium::KeyEvent::new(cambium::Key::Named(key));
        let at = FrisketA11yTarget::Divider(at);
        let (events, _) = self.frisket.answer_in_panes(&at, key);
        events.into_iter().fold(false, |moved, event| {
            self.apply_tile_event(event, None) || moved
        })
    }

    /// A menu that opens takes the focus, at what is chosen in it or else at its first item.
    fn enter_open_menu(&mut self) {
        let Some(menu) = self.chrome_menu else {
            return;
        };
        if self.accessibility.frisket_focus() != Some(&menu.opener()) {
            return;
        }
        let first = match menu.holds {
            MenuOf::Engines => {
                let chrome = self.chrome_model();
                let first = chrome.engine_choices.first().copied();
                let choice = chrome.engine_selected.or(first);
                choice.map(ChromeAction::ChooseEngine)
            },
            MenuOf::Moves => Some(ChromeAction::MovePane(0)),
        };
        if let Some(first) = first {
            let first = FrisketA11yTarget::ChromeAction(first);
            self.accessibility
                .set_focus(WorkspaceA11yFocus::Frisket(first));
        }
    }

    /// Opens the menu with the ways that a tab's pane can go, for a key or the other button of the
    /// mouse on the tab.
    pub(super) fn open_tab_menu(&mut self, tile: TileId) {
        self.press_chrome(FrisketA11yTarget::Tab(tile));
        if !self.config.chrome || self.workspace.focused_tile() != Some(tile) {
            return;
        }
        self.focus_chrome(FrisketA11yTarget::Tab(tile));
        self.chrome_menu = Some(ChromeMenu {
            tile,
            holds: MenuOf::Moves,
            from_tab: true,
        });
        self.enter_open_menu();
    }

    /// Takes a pane elsewhere, the way that was chosen in its menu.
    pub(super) fn move_pane(&mut self, at: usize) -> bool {
        let Some(menu) = self.chrome_menu.take() else {
            return false;
        };
        let focus = self.accessibility.frisket_focus();
        if let Some(FrisketA11yTarget::ChromeAction(ChromeAction::MovePane(_))) = focus {
            let opener = menu.opener();
            self.accessibility
                .set_focus(WorkspaceA11yFocus::Frisket(opener));
        }
        match self.workspace.tree().moves(menu.tile).into_iter().nth(at) {
            // A window needs the event loop, which a press does not have.
            Some((TileMove::Out, _)) => self.tearout_requested = Some(menu.tile),
            Some((_, event)) => {
                self.apply_tile_event(event, None);
            },
            None => {},
        }
        true
    }

    fn type_in_field(&mut self, at: Option<FrisketA11yTarget>, key: &Key, state: ElementState) {
        let edits = self.chrome_address.is_some() || self.chrome_controls.has_focus();
        if state != ElementState::Pressed {
            return;
        }
        if let (false, Some(at)) = (edits, &at) {
            self.focus_chrome(at.clone());
            if matches!(key, Key::Named(NamedKey::Enter)) {
                return;
            }
        }
        self.type_in_chrome(key, state);
        if at == Some(ADDRESS) && self.chrome_address.is_none() {
            self.leave_chrome();
        }
    }

    fn step_back_in_chrome(&mut self, from: &FrisketA11yTarget) {
        let action = match from {
            FrisketA11yTarget::ChromeAction(action) => Some(*action),
            _ => None,
        };
        if let Some(menu) = self.chrome_menu {
            self.focus_chrome(menu.opener());
        } else if self.chrome_controls.has_focus() {
            self.blur_controls();
        } else if self.chrome_appearance_open && action.is_some_and(is_of_the_drawer) {
            self.clear_chrome_appearance();
            self.focus_chrome(FrisketA11yTarget::ChromeAction(
                ChromeAction::ToggleAppearance,
            ));
        } else {
            if *from == ADDRESS {
                self.chrome_status = ChromeStatus::Ready;
            }
            self.leave_chrome();
        }
    }

    /// Keeps the focus somewhere when the control that had it is gone, and draws its ring.
    pub(super) fn settle_chrome_focus(&mut self) {
        let lost = self
            .accessibility
            .frisket_focus()
            .filter(|at| !self.frisket.has(at))
            .cloned();
        if let Some(lost) = lost {
            let back = way_back(&lost, self.workspace.focused_tile());
            match back.filter(|back| self.frisket.has(back)) {
                Some(back) => {
                    self.accessibility
                        .set_focus(WorkspaceA11yFocus::Frisket(back));
                },
                None => self.leave_chrome(),
            }
        }
        self.frisket.show_focus(self.accessibility.frisket_focus());
    }

    /// A press with the pointer. The keyboard goes where it lands: to a field, or to the page.
    pub(super) fn pointer_down(&mut self) -> bool {
        let field = match self.frisket.hit(self.cursor.0, self.cursor.1) {
            Some(FrisketHit::ChromeAction(action)) if self.csd_resize_edge().is_none() => {
                Some(FrisketA11yTarget::ChromeAction(action)).filter(is_field)
            },
            _ => None,
        };
        let redraw = self.press_under_pointer();
        // The press has opened or closed the menu itself.
        let gave_back = match field {
            Some(field) => {
                self.focus_chrome(field);
                true
            },
            None => self.give_back_the_keyboard(),
        };
        redraw || gave_back
    }
}

impl TearoutWindow {
    /// The same in a window that holds one pane, which has no controls but its tabs.
    pub(super) fn walk_chrome(&mut self, key: &Key, state: ElementState) -> Option<TearoutEvent> {
        let at = self.accessibility.frisket_focus().cloned();
        let pressed = state == ElementState::Pressed;
        let modifiers = modifiers_of(self.modifiers);
        let mut asked = Vec::new();
        let focus = match self.frisket.key(at.as_ref(), key, pressed, modifiers) {
            ChromeKey::Page => return None,
            ChromeKey::Nothing
            | ChromeKey::Field
            | ChromeKey::Press(_)
            | ChromeKey::Menu(_) => at.clone(),
            ChromeKey::Go(target) | ChromeKey::GoAndPress(target) => Some(target),
            ChromeKey::Back(_) | ChromeKey::Leave => None,
            ChromeKey::Panes(events, focus) => {
                asked = events;
                focus.or(at.clone())
            },
        };
        for event in asked {
            if !self.workspace.apply(&event) {
                continue;
            }
            if self.workspace.tree().tiles().is_empty() {
                return Some(TearoutEvent::Close);
            }
            self.refresh_tree();
        }
        self.move_focus(focus);
        Some(TearoutEvent::Keep { redraw: true })
    }

    /// Gives the keyboard to a tab, or back to the page. Says whether it went elsewhere.
    pub(super) fn move_focus(&mut self, to: Option<FrisketA11yTarget>) -> bool {
        if to.is_some() != self.accessibility.frisket_focus().is_some() {
            let effect = self.workspace.input(SessionInput::Focus(to.is_none()));
            self.apply_effect(effect);
        }
        match to {
            Some(to) => self
                .accessibility
                .set_focus(WorkspaceA11yFocus::Frisket(to)),
            None => self.accessibility.leave_frisket(),
        }
    }
}

#[cfg(test)]
#[path = "chrome_keys/tests.rs"]
mod tests;
