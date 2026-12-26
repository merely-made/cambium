//! Follows the pointer and the focus, and tells elements when the content that goes with them is
//! to show and to go.
use std::time::Duration;

use super::*;
use crate::hover_content::{HoverContent, HoverDelays, PointerRest, Wake};
use crate::tooltip::{SHOWS_ATTRIBUTE, TIP_ATTRIBUTE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Shows when this wake comes.
    Coming(u64),
    Shown,
    /// Goes when this wake comes.
    Going(u64),
    /// A press or Escape hid it while the pointer or the focus stayed.
    PutAway,
}

struct Anchor {
    node: NodeId,
    /// What keeps the content: the pointer, and a focus that a key brought.
    pointer: bool,
    focus: bool,
    phase: Phase,
}

impl Anchor {
    fn shows(&self) -> bool {
        matches!(self.phase, Phase::Shown | Phase::Going(_))
    }

    fn is_kept(&self) -> bool {
        self.pointer || self.focus
    }
}

#[derive(Default)]
struct Wakes {
    asked: Vec<Wake>,
    last: u64,
}

impl Wakes {
    fn ask(&mut self, after: Duration) -> u64 {
        self.last += 1;
        self.asked.push(Wake {
            id: self.last,
            after,
        });
        self.last
    }
}

/// Which elements are to hear whether their content shows.
type Told = Vec<(NodeId, bool)>;

#[derive(Default)]
pub(super) struct HoverContents {
    delays: HoverDelays,
    anchors: Vec<Anchor>,
    /// What the pointer has moved onto, and the wake for when it has rested there.
    rests: Option<(NodeId, u64)>,
    wakes: Wakes,
}

impl HoverContents {
    pub(super) fn any_shown(&self) -> bool {
        self.anchors.iter().any(Anchor::shows)
    }

    /// Everything whose content shows.
    pub(super) fn shown(&self) -> impl Iterator<Item = NodeId> + '_ {
        let shown = self.anchors.iter().filter(|anchor| anchor.shows());
        shown.map(|anchor| anchor.node)
    }

    pub(super) fn ask(&mut self, after: Duration) -> u64 {
        self.wakes.ask(after)
    }

    pub(super) fn take_asked(&mut self) -> Vec<Wake> {
        std::mem::take(&mut self.wakes.asked)
    }

    fn at(&mut self, node: NodeId) -> &mut Anchor {
        let known = self.anchors.iter().position(|anchor| anchor.node == node);
        let at = known.unwrap_or_else(|| {
            self.anchors.push(Anchor {
                node,
                pointer: false,
                focus: false,
                phase: Phase::PutAway,
            });
            self.anchors.len() - 1
        });
        &mut self.anchors[at]
    }

    fn pointer(&mut self, over: &[NodeId]) -> Told {
        let mut told = Vec::new();
        // Beside one that shows, the next does not keep anyone waiting.
        let mut others = self.anchors.iter();
        let at_once = others.any(|anchor| anchor.shows() && !over.contains(&anchor.node));
        for &node in over {
            let anchor = self.at(node);
            if std::mem::replace(&mut anchor.pointer, true) {
                continue;
            }
            match anchor.phase {
                Phase::Going(_) => anchor.phase = Phase::Shown,
                Phase::PutAway if at_once => {
                    anchor.phase = Phase::Shown;
                    told.push((node, true));
                },
                Phase::PutAway => {
                    let wake = self.wakes.ask(self.delays.show);
                    self.at(node).phase = Phase::Coming(wake);
                },
                Phase::Coming(_) | Phase::Shown => {},
            }
        }
        let another = !told.is_empty();
        let (wakes, delays) = (&mut self.wakes, self.delays);
        self.anchors.retain_mut(|anchor| {
            anchor.pointer &= over.contains(&anchor.node);
            if !anchor.is_kept() && anchor.phase == Phase::Shown && !another {
                anchor.phase = Phase::Going(wakes.ask(delays.hide));
            }
            let lingers = matches!(anchor.phase, Phase::Going(_)) && !another;
            leave_or_tell(anchor, anchor.is_kept() || lingers, &mut told)
        });
        told
    }

    fn focus(&mut self, around: &[NodeId], brought: bool) -> Told {
        let mut told = Vec::new();
        for &node in around.iter().filter(|_| brought) {
            let anchor = self.at(node);
            if std::mem::replace(&mut anchor.focus, true) {
                continue;
            }
            if !anchor.shows() {
                told.push((node, true));
            }
            anchor.phase = Phase::Shown;
        }
        let another = !told.is_empty();
        self.anchors.retain_mut(|anchor| {
            let left = anchor.focus && !around.contains(&anchor.node);
            anchor.focus &= !left;
            leave_or_tell(anchor, anchor.is_kept() || !(left || another), &mut told)
        });
        told
    }

    fn put_away(&mut self, which: impl Fn(NodeId) -> bool) -> Told {
        let mut told = Vec::new();
        self.anchors.retain_mut(|anchor| {
            if which(anchor.node) {
                if anchor.shows() {
                    told.push((anchor.node, false));
                }
                anchor.phase = Phase::PutAway;
            }
            anchor.is_kept() || anchor.phase != Phase::PutAway
        });
        told
    }

    fn keep(&mut self, in_use: impl Fn(NodeId) -> bool) -> Told {
        let mut told = Vec::new();
        self.anchors
            .retain_mut(|anchor| leave_or_tell(anchor, in_use(anchor.node), &mut told));
        told
    }

    fn woken(&mut self, id: u64) -> Told {
        let mut told = Vec::new();
        self.anchors.retain_mut(|anchor| {
            if anchor.phase == Phase::Coming(id) {
                anchor.phase = Phase::Shown;
                told.push((anchor.node, true));
            }
            leave_or_tell(anchor, anchor.phase != Phase::Going(id), &mut told)
        });
        told
    }
}

fn leave_or_tell(anchor: &Anchor, stays: bool, told: &mut Told) -> bool {
    if !stays && anchor.shows() {
        told.push((anchor.node, false));
    }
    stays
}

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    fn has_hover_content(&self, node: NodeId) -> bool {
        self.has_tip(node) || self.takes_operation(node, HoverContent::KIND)
    }

    fn has_tip(&self, node: NodeId) -> bool {
        let dom = self.dom.borrow();
        dom.is_live(node) && attr(&dom, node, TIP_ATTRIBUTE).is_some()
    }

    /// The tips that show now.
    pub(super) fn tips(&self) -> Vec<NodeId> {
        let shown = self.hover_contents.shown();
        shown.flat_map(|node| self.tips_of(node)).collect()
    }

    fn tips_of(&self, node: NodeId) -> Vec<NodeId> {
        if !self.has_tip(node) {
            return Vec::new();
        }
        let dom = self.dom.borrow();
        let mut parts = dom.dom_children(node).into_iter().collect::<Vec<_>>();
        parts.retain(|&part| attr(&dom, part, "role") == Some("tooltip"));
        parts
    }

    /// Styles show the tip of an element that has this mark.
    fn mark_tip(&mut self, node: NodeId, shown: bool) {
        if !shown {
            for tip in self.tips_of(node) {
                self.put_layer_back(tip);
            }
        }
        let mark = crate::attr_qual(SHOWS_ATTRIBUTE);
        let mut dom = self.dom.borrow_mut();
        if shown {
            dom.set_attribute(node, mark, "");
        } else {
            dom.remove_attribute(node, mark);
        }
    }

    /// What has content of its own among a node and everything around it.
    fn with_hover_content(&self, node: Option<NodeId>) -> Vec<NodeId> {
        let Some(node) = node.filter(|node| self.node_is_admitted(*node)) else {
            return Vec::new();
        };
        let mut around = self.heard_from(node);
        around.retain(|node| self.has_hover_content(*node));
        around
    }

    fn tell_hover_content(&mut self, state: &mut State, mut told: Told) -> (Vec<Action>, bool) {
        // First what goes, so that an app can keep which one shows in a single place.
        told.sort_by_key(|(_, shown)| *shown);
        let mut actions = Vec::new();
        let mut heard = false;
        let outcome = self.last_outcome;
        for (node, shown) in told {
            if self.has_tip(node) {
                self.mark_tip(node, shown);
            }
            let path = self.ctx.operation_handler(node, HoverContent::KIND);
            if let Some(path) = path.map(<[ViewId]>::to_vec) {
                actions.extend(self.deliver(state, path, DynMessage::new(HoverContent { shown })));
                heard = true;
            }
        }
        self.last_outcome = outcome;
        (actions, heard)
    }

    fn after_hover_content(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        told: Told,
    ) -> (Vec<Action>, bool) {
        let (actions, heard) = self.tell_hover_content(state, told);
        if heard {
            self.rebuild(logic, state);
        }
        (actions, heard)
    }

    fn answer_hover_content(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        told: Told,
    ) -> (Vec<Action>, bool) {
        self.last_outcome = if told.is_empty() {
            DispatchOutcome::Unhandled
        } else {
            DispatchOutcome::Handled
        };
        self.after_hover_content(logic, state, told)
    }

    /// The pointer is over `hit` now, or over nothing. While something holds the pointer it counts
    /// as being over nothing. Answers also whether anything heard of it.
    pub(crate) fn pointer_over(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        hit: Option<NodeId>,
    ) -> (Vec<Action>, bool) {
        self.scrub_dead_interaction_handles();
        let over = self.with_hover_content(hit.filter(|_| self.pointer_capture.is_none()));
        let told = self.hover_contents.pointer(&over);
        self.answer_hover_content(logic, state, told)
    }

    pub(crate) fn set_hover_delays(&mut self, delays: HoverDelays) {
        self.hover_contents.delays = delays;
    }

    pub(super) fn wake_hover_content(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        id: u64,
    ) -> (Vec<Action>, bool) {
        let rests = self.hover_contents.rests;
        if let Some((node, _)) = rests.filter(|(_, wake)| *wake == id) {
            let actions = self.dispatch_operation(logic, state, node, PointerRest);
            return (actions, self.last_outcome.was_taken());
        }
        let told = self.hover_contents.woken(id);
        self.answer_hover_content(logic, state, told)
    }

    /// The pointer is moving on an element, or on none that hears it.
    pub(super) fn pointer_moves_on(&mut self, node: Option<NodeId>) {
        let node = node.filter(|node| self.takes_operation(*node, PointerRest::KIND));
        let contents = &mut self.hover_contents;
        if contents.rests.map(|(node, _)| node) != node {
            let after = contents.delays.menu;
            contents.rests = node.map(|node| (node, contents.wakes.ask(after)));
        }
    }

    /// The focus has moved. What a key brought it to shows its content, and what it left hides it.
    pub(super) fn focus_moved(&mut self, state: &mut State, brought: bool) -> (Vec<Action>, bool) {
        let around = self.with_hover_content(self.focus);
        let told = self.hover_contents.focus(&around, brought);
        self.tell_hover_content(state, told)
    }

    /// A press puts away what goes with the pressed thing, unless it was on that content itself.
    pub(super) fn pressed(&mut self, state: &mut State, node: NodeId) -> (Vec<Action>, bool) {
        self.pointer_moves_on(None);
        let mut pressed = Vec::new();
        let mut on_content = false;
        for node in self.heard_from(node) {
            on_content |= attr(&self.dom.borrow(), node, "role") == Some("tooltip");
            if self.has_hover_content(node) && !std::mem::take(&mut on_content) {
                pressed.push(node);
            }
        }
        let told = self.hover_contents.put_away(|node| pressed.contains(&node));
        self.tell_hover_content(state, told)
    }

    pub(super) fn escape_hover_content(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
    ) -> Vec<Action> {
        let told = self.hover_contents.put_away(|_| true);
        self.after_hover_content(logic, state, told).0
    }

    /// Lets go of what a rebuild took away or put out of use. Answers whether anything heard of it.
    pub(super) fn settle_hover_contents(&mut self, state: &mut State) -> bool {
        let mut contents = std::mem::take(&mut self.hover_contents);
        let told =
            contents.keep(|node| self.has_hover_content(node) && self.node_is_admitted(node));
        self.hover_contents = contents;
        self.tell_hover_content(state, told).1
    }
}

#[cfg(test)]
#[path = "hover_contents_tests.rs"]
mod tests;
