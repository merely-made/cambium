//! What Tab stops at, lists whose items share one stop, and where Tab goes on while nothing has
//! the focus.
use super::*;

/// The roles of lists that Tab stops at only once. Other keys go through them.
const COMPOSITES: [&str; 9] = [
    "grid",
    "listbox",
    "menu",
    "menubar",
    "radiogroup",
    "tablist",
    "toolbar",
    "tree",
    "treegrid",
];

/// Which item of its list gets the focus once a key has been answered.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ItemFocus {
    /// The n-th with this role, or the last one if there are fewer by then.
    At(&'static str, usize),
    /// The n-th with this role, if the app has selected it.
    Selected(&'static str, usize),
    /// The one that Tab stops at.
    Stop,
}

/// Where Tab goes on from while nothing has the focus.
#[derive(Clone, Copy, Debug)]
pub(super) enum LeftOff {
    /// This had it, or was pressed.
    At(NodeId),
    /// What had it came before this and is gone.
    Before(NodeId),
}

/// The Tab stops of the page, and the places on both sides of where the focus is or was.
struct Stops {
    all: Vec<NodeId>,
    back: Option<usize>,
    ahead: usize,
}

/// Goes through what can have the focus, in the order of the page.
struct Focusables<'a> {
    dom: &'a ScriptedDom,
    ctx: &'a GenetCtx,
    /// Only what Tab stops at.
    stops: bool,
    /// Counts in any case.
    focused: Option<NodeId>,
    left_off: Option<NodeId>,
    /// How many come before the place that was left off at.
    before: Option<usize>,
    found: Vec<NodeId>,
}

impl Focusables<'_> {
    fn collect(&mut self, node: NodeId, enabled: bool) {
        if self.left_off == Some(node) {
            self.before = Some(self.found.len());
        }
        if hides(self.dom, node) || is_aria_hidden(self.dom, node) {
            return;
        }
        let enabled = enabled && attr(self.dom, node, DISABLED_ATTRIBUTE).is_none();
        let counts = enabled
            && self.ctx.is_focusable(node)
            && !(self.stops && tab_passes_over(self.dom, node));
        if counts || self.focused == Some(node) {
            self.found.push(node);
        }
        for child in self.dom.dom_children(node) {
            self.collect(child, enabled);
        }
    }
}

/// Whether the element has a `tabindex` below 0, which keeps Tab from stopping at it. A press or a
/// request still focuses it.
pub fn tab_passes_over(dom: &ScriptedDom, node: NodeId) -> bool {
    let index = attr(dom, node, "tabindex").and_then(|index| index.trim().parse::<i64>().ok());
    index.is_some_and(|index| index < 0)
}

fn is_composite(dom: &ScriptedDom, node: NodeId) -> bool {
    attr(dom, node, "role").is_some_and(|role| COMPOSITES.contains(&role))
}

/// The items of a list, without those of a list in it.
fn items(dom: &ScriptedDom, list: NodeId, role: &str) -> Vec<NodeId> {
    let mut found = Vec::new();
    for child in dom.dom_children(list) {
        if attr(dom, child, "role") == Some(role) {
            found.push(child);
        }
        if !is_composite(dom, child) {
            found.extend(items(dom, child, role));
        }
    }
    found
}

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    fn collect_focusables(
        &self,
        node: NodeId,
        start: impl FnOnce(&mut Focusables<'_>),
    ) -> (Vec<NodeId>, Option<usize>) {
        let dom = self.dom.borrow();
        if !node_is_accessibility_admitted_in_dom(&dom, node) {
            return (Vec::new(), None);
        }
        let mut focusables = Focusables {
            dom: &dom,
            ctx: &self.ctx,
            stops: true,
            focused: None,
            left_off: None,
            before: None,
            found: Vec::new(),
        };
        start(&mut focusables);
        focusables.collect(node, disabled::disabled_at(&dom, node).is_none());
        (focusables.found, focusables.before)
    }

    /// Everything that can have the focus now.
    pub(crate) fn focusables(&self) -> Vec<NodeId> {
        self.focusables_in(self.modal_scope().unwrap_or(self.mount))
    }

    pub(super) fn focusables_in(&self, node: NodeId) -> Vec<NodeId> {
        self.collect_focusables(node, |all| all.stops = false).0
    }

    /// What Tab stops at, one after another.
    pub(crate) fn tab_stops(&self) -> Vec<NodeId> {
        self.tab_stops_in(self.modal_scope().unwrap_or(self.mount))
    }

    pub(super) fn tab_stops_in(&self, node: NodeId) -> Vec<NodeId> {
        self.collect_focusables(node, |_| {}).0
    }

    fn stops_around(&self, within: NodeId) -> Stops {
        let left_off = self.left_off.filter(|_| self.focus.is_none());
        let (all, before) = self.collect_focusables(within, |stops| {
            // Tab goes on from a control that was turned off while it had the focus.
            stops.focused = self.focus;
            stops.left_off = left_off.map(|(LeftOff::At(node) | LeftOff::Before(node))| node);
        });
        let place = |node| all.iter().position(|stop| *stop == node);
        let (back, ahead) = match (self.focus.and_then(place), left_off, before) {
            (Some(at), ..) => (at.checked_sub(1), at + 1),
            (None, Some(LeftOff::At(node)), Some(before)) if all.get(before) == Some(&node) => {
                (before.checked_sub(1), before + 1)
            },
            (None, _, Some(before)) => (before.checked_sub(1), before),
            (None, _, None) => (all.len().checked_sub(1), 0),
        };
        Stops { all, back, ahead }
    }

    pub(crate) fn focus_traverse(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        forward: bool,
    ) {
        let scope = self.modal_scope();
        let exits = self.focus_exits && scope.is_none();
        let Stops { all, back, ahead } = self.stops_around(scope.unwrap_or(self.mount));
        let next = if forward { Some(ahead) } else { back };
        let next = next.and_then(|next| all.get(next)).copied();
        if next.is_none() && exits {
            self.focus_exit = Some(if forward {
                FocusExit::Forward
            } else {
                FocusExit::Backward
            });
            self.set_focus(logic, state, None);
            self.left_off = None;
            return;
        }
        let around = if forward { all.first() } else { all.last() };
        let Some(next) = next.or(around.copied()).or(scope) else {
            return;
        };
        self.set_focus(logic, state, Some(next));
        // Also when there is only one, and the page was scrolled away from it.
        self.focus_to_show = self.focus;
    }

    /// Where the focus was, once what had it is gone. `next` says what followed each part around
    /// it.
    pub(super) fn left_off(&self, around: &[NodeId], next: &[Option<NodeId>]) -> Option<LeftOff> {
        let dom = self.dom.borrow();
        let had = around.first().filter(|node| dom.is_live(**node));
        if let Some(node) = had {
            return Some(LeftOff::At(*node));
        }
        for (node, next) in around.iter().zip(next) {
            if dom.is_live(*node) {
                let mut behind = layers::chain(&dom, *node);
                return behind
                    .find_map(|node| dom.next_sibling(node))
                    .map(LeftOff::Before);
            }
            if let Some(next) = next.filter(|next| dom.is_live(*next)) {
                return Some(LeftOff::Before(next));
            }
        }
        None
    }

    /// Where the focus goes when the item of a list is gone that had it: to where Tab stops in
    /// that list now.
    pub(super) fn kept_in_list(&self, around: &[NodeId]) -> Option<NodeId> {
        let list = {
            let dom = self.dom.borrow();
            let mut around = around.iter().skip(1);
            *around.find(|node| dom.is_live(**node) && is_composite(&dom, **node))?
        };
        self.tab_stops_in(list).first().copied()
    }

    /// The item that a key handler asked for, in the list around the handler's element.
    pub(super) fn item_asked_for(&self, from: NodeId, asked: ItemFocus) -> Option<NodeId> {
        let dom = self.dom.borrow();
        let mut around = layers::chain(&dom, from);
        let list = around.find(|node| is_composite(&dom, *node))?;
        // The list can also belong to what this tree is mounted in.
        if list != self.root.node && !around.any(|node| node == self.root.node) {
            return None;
        }
        let item = match asked {
            ItemFocus::At(role, index) => {
                let items = items(&dom, list, role);
                items.get(index).or(items.last()).copied()
            },
            ItemFocus::Selected(role, index) => {
                let item = items(&dom, list, role).get(index).copied();
                item.filter(|item| {
                    let mut says = ["aria-selected", "aria-checked"].iter();
                    says.any(|name| attr(&dom, *item, name) == Some("true"))
                })
            },
            ItemFocus::Stop => self.tab_stops_in(list).first().copied(),
        };
        item.filter(|item| self.ctx.is_focusable(*item))
    }
}

#[cfg(test)]
#[path = "tab_order_tests.rs"]
mod tests;
