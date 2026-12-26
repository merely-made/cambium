//! Moves what is open over the rest, tips included, for a host that keeps it in view.
use std::fmt::Write as _;

use super::*;
use crate::{OpenOver, Shift, attr_qual};

/// An open layer that was moved, by what stands at the end of its own style.
pub(super) struct Aside {
    shift: Shift,
    /// Its margins on the left, right, top and bottom without that.
    margins: [f32; 4],
    style: String,
}

/// What brings a layer with these margins to where it goes.
fn style_for(shift: Shift, [left, right, top, bottom]: [f32; 4]) -> String {
    let mut style = String::new();
    let (x, y) = shift.by;
    let mut say = |name: &str, px: f32| write!(style, ";{name}:{px}px").expect("a string");
    if x != 0.0 {
        say("margin-left", left + x);
        say("margin-right", right - x);
    }
    if y != 0.0 {
        say("margin-top", top + y);
        say("margin-bottom", bottom - y);
    }
    if let Some(height) = shift.height {
        say("max-height", height);
        style.push_str(";overflow-y:auto");
    }
    style
}

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    fn style_of(&self, node: NodeId) -> String {
        let style = attr_qual("style");
        let dom = self.dom.borrow();
        let style = dom.attribute(node, &style.ns, &style.local);
        style.unwrap_or_default().to_owned()
    }

    /// What is open over the rest, the last on top, for a host that keeps it in view.
    pub(crate) fn open_layers(&self) -> Vec<OpenOver> {
        let shifted = |node| {
            let aside = self.aside.get(&node)?;
            // The view may have written the style again.
            self.style_of(node)
                .ends_with(&aside.style)
                .then_some(aside.shift)
        };
        let pop_ups = self.ctx.pop_ups();
        let layers = self.layers.iter().map(|layer| layer.node);
        let mut open: Vec<_> = layers
            .map(|node| (node, pop_ups.contains(&node)))
            .collect();
        for node in pop_ups.iter().copied().chain(self.tips()) {
            if open.iter().any(|(known, _)| *known == node) {
                continue;
            }
            // It is as high as what it opened in.
            let dom = self.dom.borrow();
            let around: Vec<_> = layers::chain(&dom, node).collect();
            let below = open.iter().rposition(|(layer, _)| around.contains(layer));
            open.insert(below.map_or(0, |below| below + 1), (node, true));
        }
        open.into_iter()
            .map(|(node, pops_up)| OpenOver {
                node,
                shift: shifted(node).unwrap_or_default(),
                pops_up,
            })
            .collect()
    }

    /// A tip that is put away comes back where its styles put it.
    pub(super) fn put_layer_back(&mut self, node: NodeId) {
        if self.aside.contains_key(&node) {
            self.move_layer(node, Shift::default(), [0.0; 4]);
        }
    }

    /// Moves an open layer from where its styles put it. `margins` are the ones that it has on the
    /// left, right, top and bottom while it has not been moved.
    pub(crate) fn move_layer(&mut self, node: NodeId, shift: Shift, margins: [f32; 4]) {
        let mut own = self.style_of(node);
        let mut margins = margins;
        if let Some(aside) = self.aside.remove(&node)
            && let Some(rest) = own.strip_suffix(&aside.style)
        {
            own.truncate(rest.len());
            margins = aside.margins;
        }
        if shift != Shift::default() {
            let style = style_for(shift, margins);
            own.push_str(&style);
            let aside = Aside {
                shift,
                margins,
                style,
            };
            self.aside.insert(node, aside);
        }
        let open = self.open_layers();
        self.aside
            .retain(|node, _| open.iter().any(|open| open.node == *node));
        let mut dom = self.dom.borrow_mut();
        if own.is_empty() {
            dom.remove_attribute(node, attr_qual("style"));
        } else {
            dom.set_attribute(node, attr_qual("style"), &own);
        }
    }
}
