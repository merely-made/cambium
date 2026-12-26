//! The keyboard in the window's own controls: the toolbar, the tabs, the dividers and the drawers.
//!
//! F6 leads there from the page and back. Tab goes through them in the order they are read, with
//! one stop for a menu, a set of radio buttons and a row of tabs. The arrow keys go on inside
//! those, Enter and Space press, and Escape goes back one step.

use cambium::{Key, KeyEvent, Modifiers, NamedKey};
use winit::keyboard::{Key as WinitKey, NamedKey as WinitNamedKey};
use workbench::TileEvent;

use super::*;

/// What a key says to whoever holds the window.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ChromeKey {
    /// The key is for the page.
    Page,
    /// The key is for the field that has the focus.
    Field,
    /// The key is for the window's own controls, and does nothing there.
    Nothing,
    /// The focus goes there.
    Go(FrisketA11yTarget),
    /// The focus goes there, and what is there is pressed.
    GoAndPress(FrisketA11yTarget),
    Press(FrisketA11yTarget),
    /// Asks for the ways that this tab's pane can go.
    Menu(TileId),
    /// Cambium's answer for the panes, and where the focus goes with it.
    Panes(Vec<TileEvent>, Option<FrisketA11yTarget>),
    /// One step back: out of a menu, out of a drawer, or to the page.
    Back(FrisketA11yTarget),
    Leave,
}

/// A control that the keyboard can reach.
struct Stop {
    target: FrisketA11yTarget,
    enabled: bool,
    role: Option<String>,
    chosen: bool,
    set: Option<NodeId>,
    /// Whether Tab stops here, where the control says so itself.
    own: Option<bool>,
    by_tab: bool,
}

impl Stop {
    fn at(dom: &ScriptedDom, node: NodeId) -> Option<Self> {
        let (target, enabled) = target_in(dom, node)?;
        let own = attr(dom, node, "tabindex")
            .and_then(|index| index.parse::<i32>().ok())
            .map(|index| index >= 0);
        Some(Self {
            target,
            enabled,
            role: attr(dom, node, "role"),
            chosen: attr(dom, node, "aria-checked").as_deref() == Some("true"),
            set: std::iter::successors(dom.parent(node), |node| dom.parent(*node)).find(|node| {
                let role = attr(dom, *node, "role");
                matches!(role.as_deref(), Some("menu" | "radiogroup" | "tablist"))
            }),
            own,
            by_tab: own.unwrap_or(true) && enabled,
        })
    }
}

/// What a press on `node` is for, and whether it can be pressed now.
pub(super) fn target_in(dom: &ScriptedDom, node: NodeId) -> Option<(FrisketA11yTarget, bool)> {
    if let Some((action, enabled)) = chrome_control(dom, node) {
        return Some((FrisketA11yTarget::ChromeAction(action), enabled));
    }
    if let Some(tile) = close_target(dom, node) {
        return Some((FrisketA11yTarget::Close(tile), true));
    }
    if let Some(divider) = divider_node(dom, node) {
        // One that can't be moved has no place in the order of the Tab key.
        attr(dom, divider, "tabindex")?;
        return divider_target(dom, divider).map(|at| (FrisketA11yTarget::Divider(at), true));
    }
    tab_target(dom, node).map(|tile| (FrisketA11yTarget::Tab(tile), true))
}

/// The element of a control that takes the focus. A tab has one inside it, beside its button.
pub(super) fn node_of(dom: &ScriptedDom, target: &FrisketA11yTarget) -> Option<NodeId> {
    let of_it = |node: &NodeId| target_in(dom, *node).is_some_and(|(found, _)| found == *target);
    let nodes: Vec<NodeId> = nodes_in_document(dom).into_iter().filter(of_it).collect();
    let focusable = nodes
        .iter()
        .find(|node| attr(dom, **node, "tabindex").is_some());
    focusable.or(nodes.first()).copied()
}

pub(crate) fn is_field(target: &FrisketA11yTarget) -> bool {
    use ChromeAction::{Address, ControlRow, ControlSearch};
    matches!(
        target,
        FrisketA11yTarget::ChromeAction(Address | ControlSearch | ControlRow(_))
    )
}

impl FrisketSurface {
    /// What a key means, with the focus on `at` or in the page.
    pub fn key(
        &self,
        at: Option<&FrisketA11yTarget>,
        key: &WinitKey,
        pressed: bool,
        modifiers: Modifiers,
    ) -> ChromeKey {
        let is_f6 = matches!(key, WinitKey::Named(WinitNamedKey::F6));
        let Some(at) = at else {
            return match self.first_stop(false) {
                Some(first) if is_f6 && pressed => ChromeKey::Go(first),
                _ => ChromeKey::Page,
            };
        };
        if is_f6 && pressed {
            return ChromeKey::Leave;
        }
        let Some(event) = cambium_winit::key_event_from_winit(key, modifiers) else {
            return ChromeKey::Nothing;
        };
        let named = match event.key {
            Key::Named(named) => Some(named),
            _ => None,
        };
        if is_field(at) && !matches!(named, Some(NamedKey::Tab | NamedKey::Escape)) {
            return ChromeKey::Field;
        }
        if !pressed {
            return ChromeKey::Nothing;
        }
        if let Some(NamedKey::Tab) = named
            && !event.is_shortcut()
        {
            let next = self.next_stop(at, modifiers.shift);
            return next.map_or(ChromeKey::Leave, ChromeKey::Go);
        }
        if let Some(NamedKey::Escape) = named {
            return ChromeKey::Back(at.clone());
        }
        let asks_for_a_menu = named == Some(NamedKey::ContextMenu)
            || named == Some(NamedKey::F10) && modifiers.shift && !event.is_shortcut();
        if let (true, FrisketA11yTarget::Tab(tile)) = (asks_for_a_menu, at) {
            return ChromeKey::Menu(*tile);
        }
        if !matches!(at, FrisketA11yTarget::ChromeAction(_)) {
            let (events, focus) = self.answer_in_panes(at, event);
            return ChromeKey::Panes(events, focus);
        }
        if event.presses() {
            return ChromeKey::Press(at.clone());
        }
        named
            .filter(|_| !event.is_shortcut())
            .and_then(|named| self.step_in_set(at, named))
            .unwrap_or(ChromeKey::Nothing)
    }

    /// The controls that show, in the order they are read.
    fn stops(&self) -> Vec<Stop> {
        let dom = self.document.dom();
        let shown = nodes_in_document(dom).into_iter().filter(|node| {
            self.document.rendered_visible(*node) && self.document.fragment_rect(*node).is_some()
        });
        let mut stops: Vec<Stop> = Vec::new();
        for stop in shown.filter_map(|node| Stop::at(dom, node)) {
            match stops.iter_mut().find(|known| known.target == stop.target) {
                Some(known) if known.own.is_none() && stop.own.is_some() => *known = stop,
                Some(_) => {},
                None => stops.push(stop),
            }
        }
        // Tab enters a set at what is chosen in it, or else at its start.
        let mut entries: Vec<(NodeId, usize)> = Vec::new();
        for (at, stop) in stops.iter().enumerate() {
            let (Some(set), None, true) = (stop.set, stop.own, stop.enabled) else {
                continue;
            };
            match entries.iter_mut().find(|(known, _)| *known == set) {
                Some((_, entry)) if stop.chosen && !stops[*entry].chosen => *entry = at,
                Some(_) => {},
                None => entries.push((set, at)),
            }
        }
        for (at, stop) in stops.iter_mut().enumerate() {
            if stop.set.is_some() && stop.own.is_none() {
                stop.by_tab = entries.iter().any(|(_, entry)| *entry == at);
            }
        }
        stops
    }

    /// Where the keyboard comes in from the page: at the address, or else at the first control, or
    /// at the last one with Shift+Tab.
    pub fn first_stop(&self, backward: bool) -> Option<FrisketA11yTarget> {
        let address = FrisketA11yTarget::ChromeAction(ChromeAction::Address);
        let mut stops = self.stops();
        stops.retain(|stop| stop.by_tab);
        if backward {
            return stops.pop().map(|stop| stop.target);
        }
        let at = stops.iter().position(|stop| stop.target == address);
        (!stops.is_empty()).then(|| stops.swap_remove(at.unwrap_or(0)).target)
    }

    fn next_stop(&self, from: &FrisketA11yTarget, backward: bool) -> Option<FrisketA11yTarget> {
        let stops = self.stops();
        let at = stops.iter().position(|stop| stop.target == *from);
        let Some(at) = at else {
            return self.first_stop(backward);
        };
        let here = &stops[at];
        let is_next = |stop: &&Stop| {
            let same_set = here.set.is_some() && here.set == stop.set;
            stop.by_tab && !(same_set && stop.own.is_none())
        };
        let next = match backward {
            false => stops[at + 1..].iter().find(is_next),
            true => stops[..at].iter().rev().find(is_next),
        };
        next.map(|stop| stop.target.clone())
    }

    /// Where an arrow key goes in a menu or in a set of radio buttons, which it also chooses.
    fn step_in_set(&self, from: &FrisketA11yTarget, key: NamedKey) -> Option<ChromeKey> {
        let stops = self.stops();
        let set = stops.iter().find(|stop| stop.target == *from)?.set?;
        let members: Vec<&Stop> = stops
            .iter()
            .filter(|stop| stop.set == Some(set) && stop.enabled)
            .collect();
        let at = members.iter().position(|stop| stop.target == *from)?;
        let next = match key {
            NamedKey::ArrowRight | NamedKey::ArrowDown => (at + 1) % members.len(),
            NamedKey::ArrowLeft | NamedKey::ArrowUp => (at + members.len() - 1) % members.len(),
            NamedKey::Home => 0,
            NamedKey::End => members.len() - 1,
            _ => return None,
        };
        let next = members[next];
        let target = next.target.clone();
        Some(match next.role.as_deref() {
            Some("radio") => ChromeKey::GoAndPress(target),
            _ => ChromeKey::Go(target),
        })
    }

    /// What Cambium does for a key on a tab, on the button that closes one and on a divider. The
    /// document here is a copy without handlers, so the key goes to a page that has them.
    pub fn answer_in_panes(
        &self,
        at: &FrisketA11yTarget,
        key: KeyEvent,
    ) -> (Vec<TileEvent>, Option<FrisketA11yTarget>) {
        let (dom, mut runner) = runner_for(&self.tree, self.chrome.as_ref());
        let node = node_of(&dom.borrow(), at);
        runner.set_focus(node);
        runner.dispatch_key(key);
        let dom = dom.borrow();
        let focus = runner.focus().and_then(|node| target_in(&dom, node));
        (
            runner.state().events.clone(),
            focus.map(|(target, _)| target),
        )
    }

    /// Whether the control is there, shown or not.
    pub fn has(&self, target: &FrisketA11yTarget) -> bool {
        node_of(self.document.dom(), target).is_some()
    }

    /// Draws the focus ring around `target`, and brings it into view when the focus has moved.
    pub fn show_focus(&mut self, target: Option<&FrisketA11yTarget>) {
        if self.focus.as_ref() != target {
            self.focus = target.cloned();
            self.focus_moved = target.is_some();
        }
        let node = target.and_then(|target| node_of(self.document.dom(), target));
        self.document.set_focus(node, true);
    }

    /// Scrolls a drawer to the control that has just got the focus. Says whether something moved.
    pub(super) fn follow_focus(&mut self) -> bool {
        if !std::mem::take(&mut self.focus_moved) {
            return false;
        }
        let target = self.focus.clone();
        let node = target.and_then(|target| node_of(self.document.dom(), &target));
        node.is_some_and(|node| self.document.scroll_accessible_node_into_view(node))
    }
}

#[cfg(test)]
#[path = "keys/tests.rs"]
mod tests;
