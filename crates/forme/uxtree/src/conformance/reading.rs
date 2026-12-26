//! The published trees as one, in reading order and without what is hidden.
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use accesskit::{Node, NodeId, Role, TreeId, TreeUpdate};

use super::roles::{is_named_by_contents, is_plain, is_words};
use crate::envelope::TreeAddress;

struct Entry<'a> {
    address: TreeAddress,
    node: &'a Node,
    holder: Option<usize>,
    /// Behind the last node that lies in this one.
    end: usize,
}

pub(super) struct Reading<'a> {
    entries: Vec<Entry<'a>>,
    places: HashMap<TreeAddress, usize>,
    /// What has the focus, wherever that leads.
    pub(super) focus: Option<TreeAddress>,
}

impl<'a> Reading<'a> {
    pub(super) fn new(root: TreeId, trees: &'a [TreeUpdate]) -> Self {
        let nodes: HashMap<TreeAddress, &Node> = trees
            .iter()
            .flat_map(|tree| {
                tree.nodes
                    .iter()
                    .map(|(id, node)| ((tree.tree_id, *id), node))
            })
            .collect();
        let tree = |id: TreeId| trees.iter().find(|tree| tree.tree_id == id);
        let top = |id: TreeId| Some((id, tree(id)?.tree.as_ref()?.root));

        let mut reading = Self {
            entries: Vec::new(),
            places: HashMap::new(),
            focus: None,
        };
        enum Step {
            Enter(TreeAddress, Option<usize>),
            Leave(usize),
        }
        let mut pending: Vec<Step> = Vec::new();
        pending.extend(top(root).map(|address| Step::Enter(address, None)));
        while let Some(step) = pending.pop() {
            let (address, holder) = match step {
                Step::Enter(address, holder) => (address, holder),
                Step::Leave(at) => {
                    reading.entries[at].end = reading.entries.len();
                    continue;
                },
            };
            let Some(&node) = nodes.get(&address) else {
                continue;
            };
            if node.is_hidden() || reading.places.contains_key(&address) {
                continue;
            }
            let at = reading.entries.len();
            reading.places.insert(address, at);
            reading.entries.push(Entry {
                address,
                node,
                holder,
                end: at + 1,
            });
            pending.push(Step::Leave(at));
            let guest = node.tree_id().and_then(top);
            pending.extend(guest.map(|address| Step::Enter(address, Some(at))));
            let children = node.children().iter().rev();
            pending.extend(children.map(|id| Step::Enter((address.0, *id), Some(at))));
        }

        let mut focus = tree(root).map(|tree| (root, tree.focus));
        for _ in trees {
            let guest = focus.and_then(|address| nodes.get(&address)?.tree_id());
            let Some(guest) = guest.and_then(tree) else {
                break;
            };
            focus = Some((guest.tree_id, guest.focus));
        }
        reading.focus = focus;
        reading
    }

    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn address(&self, at: usize) -> TreeAddress {
        self.entries[at].address
    }

    pub(super) fn place(&self, address: TreeAddress) -> Option<usize> {
        self.places.get(&address).copied()
    }

    /// Where another node of the same tree is.
    pub(super) fn beside(&self, at: usize, id: NodeId) -> Option<usize> {
        self.place((self.address(at).0, id))
    }

    pub(super) fn node(&self, at: usize) -> &'a Node {
        self.entries[at].node
    }

    pub(super) fn role(&self, at: usize) -> Role {
        self.node(at).role()
    }

    /// What lies in a node, however deep.
    pub(super) fn inside(&self, at: usize) -> Range<usize> {
        at + 1..self.entries[at].end
    }

    pub(super) fn is_in(&self, at: usize, holder: usize) -> bool {
        self.inside(holder).contains(&at)
    }

    /// What holds a node, from the inside out.
    pub(super) fn holders(&self, at: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.entries[at].holder, |at| self.entries[*at].holder)
    }

    /// Whether a node or something that holds it is out of use.
    pub(super) fn is_off(&self, at: usize) -> bool {
        let mut around = std::iter::once(at).chain(self.holders(at));
        around.any(|at| self.node(at).is_disabled())
    }

    /// The labels of what is out of use, unless something in use has the same.
    pub(super) fn labels_out_of_use(&self) -> HashSet<usize> {
        let labels = |is_off: bool| {
            let labelled = (0..self.len()).filter(move |at| self.is_off(*at) == is_off);
            labelled.flat_map(move |at| {
                let labels = self.node(at).labelled_by().iter();
                labels.filter_map(move |id| self.beside(at, *id))
            })
        };
        let in_use: HashSet<usize> = labels(false).collect();
        labels(true)
            .filter(|label| !in_use.contains(label))
            .collect()
    }

    /// What ARIA calls the accessibility parent: the nearest that isn't a plain container.
    pub(super) fn parent(&self, at: usize) -> Option<usize> {
        self.holders(at)
            .find(|holder| !is_plain(self.role(*holder)))
    }

    /// The accessibility children, without loose words.
    pub(super) fn children(&self, at: usize) -> impl Iterator<Item = usize> + '_ {
        let mut next = at + 1;
        let end = self.entries[at].end;
        std::iter::from_fn(move || {
            while next < end {
                let here = next;
                if is_plain(self.role(here)) {
                    next += 1;
                    continue;
                }
                next = self.entries[here].end;
                if !is_words(self.role(here)) {
                    return Some(here);
                }
            }
            None
        })
    }

    /// Its own name, that of what labels it, or what it holds.
    pub(super) fn name(&self, at: usize) -> String {
        if let Some(own) = self.own_name(at) {
            return own;
        }
        let node = self.node(at);
        let labels = node.labelled_by().iter();
        let labels = labels.filter_map(|id| self.beside(at, *id));
        let labels = labels.map(|at| self.own_name(at).unwrap_or_else(|| self.contents(at)));
        let labels = labels.collect::<Vec<_>>().join(" ");
        match labels.trim().is_empty() && is_named_by_contents(node.role()) {
            true => self.contents(at),
            false => flat(&labels),
        }
    }

    fn own_name(&self, at: usize) -> Option<String> {
        let node = self.node(at);
        let name = match is_words(node.role()) {
            true => node.value().or(node.label()),
            false => node.label(),
        };
        name.map(flat).filter(|name| !name.is_empty())
    }

    fn contents(&self, at: usize) -> String {
        let mut said = Vec::new();
        let mut next = at + 1;
        while next < self.entries[at].end {
            match self.own_name(next) {
                Some(name) => {
                    said.push(name);
                    next = self.entries[next].end;
                },
                None => next += 1,
            }
        }
        said.join(" ")
    }

    /// A node in words, for a report on another.
    pub(super) fn called(&self, at: usize) -> String {
        let name = self.name(at);
        match name.is_empty() {
            true => format!("a nameless {:?}", self.role(at)),
            false => format!("{:?} {name:?}", self.role(at)),
        }
    }
}

fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
