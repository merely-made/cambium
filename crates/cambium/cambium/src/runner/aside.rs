//! Moves what is open over the rest sideways, tips included, for a host that keeps it inside its
//! window.
use super::*;
use crate::attr_qual;

/// An open layer that was moved, by margins at the end of its own style.
pub(super) struct Aside {
    by: f32,
    margins: (f32, f32),
    style: String,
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

    /// What is open over the rest, and how far to the right each of it was moved.
    pub(crate) fn open_layers(&self) -> Vec<(NodeId, f32)> {
        let moved = |node| {
            let aside = self.aside.get(&node)?;
            // The view may have written the style again.
            self.style_of(node)
                .ends_with(&aside.style)
                .then_some(aside.by)
        };
        let layers = self.layers.iter().map(|layer| layer.node);
        layers
            .chain(self.tips())
            .map(|node| (node, moved(node).unwrap_or_default()))
            .collect()
    }

    /// A tip that is put away comes back where its styles put it.
    pub(super) fn put_layer_back(&mut self, node: NodeId) {
        if self.aside.contains_key(&node) {
            self.move_layer(node, 0.0, (0.0, 0.0));
        }
    }

    /// Moves an open layer to the right of where its styles put it. `margins` are the ones that it
    /// has on the left and the right while it has not been moved.
    pub(crate) fn move_layer(&mut self, node: NodeId, by: f32, margins: (f32, f32)) {
        let mut own = self.style_of(node);
        let mut margins = margins;
        if let Some(aside) = self.aside.remove(&node)
            && let Some(rest) = own.strip_suffix(&aside.style)
        {
            own.truncate(rest.len());
            margins = aside.margins;
        }
        if by != 0.0 {
            let (left, right) = (margins.0 + by, margins.1 - by);
            let style = format!(";margin-left:{left}px;margin-right:{right}px");
            own.push_str(&style);
            self.aside.insert(node, Aside { by, margins, style });
        }
        let (layers, tips) = (&self.layers, self.tips());
        self.aside.retain(|node, _| {
            tips.contains(node) || layers.iter().any(|layer| layer.node == *node)
        });
        let mut dom = self.dom.borrow_mut();
        if own.is_empty() {
            dom.remove_attribute(node, attr_qual("style"));
        } else {
            dom.set_attribute(node, attr_qual("style"), &own);
        }
    }
}
