use super::*;
use genet_livery::StatePseudoClass;

#[derive(Debug, Default, Eq, PartialEq)]
struct Reach {
    every: bool,
    classes: Vec<String>,
    names: Vec<String>,
}

#[derive(Default)]
struct Compound {
    own: String,
    nested: String,
}

pub(super) struct Dependencies {
    hover: Reach,
    focus: Reach,
}

fn compounds(selector: &str) -> Vec<Compound> {
    let mut found = vec![Compound::default()];
    let (mut parentheses, mut brackets) = (0_usize, 0_usize);
    let mut quote = None;
    for letter in selector.chars() {
        if quote.is_some() {
            quote = quote.filter(|open| *open != letter);
            continue;
        }
        let last = found.last_mut().expect("starts with one compound");
        match letter {
            '"' | '\'' => quote = Some(letter),
            '[' => brackets += 1,
            ']' => brackets = brackets.saturating_sub(1),
            _ if brackets > 0 => {},
            '(' => parentheses += 1,
            ')' => {
                parentheses = parentheses.saturating_sub(1);
                last.nested.push(' ');
            },
            _ if parentheses > 0 => last.nested.push(letter),
            ',' | '>' | '+' | '~' => found.push(Compound::default()),
            _ if letter.is_whitespace() => found.push(Compound::default()),
            _ => last.own.push(letter),
        }
    }
    found
}

/// Whether the text has this pseudo-class, and not only a longer one like `:focus-visible`.
fn has_pseudo(text: &str, pseudo: &str) -> bool {
    let text = text.to_ascii_lowercase();
    let mut found = text.match_indices(pseudo);
    found.any(|(at, _)| {
        !text[at + pseudo.len()..].starts_with(|next: char| next.is_alphanumeric() || next == '-')
    })
}

impl Reach {
    fn note(&mut self, compound: &Compound, pseudo: &str) {
        let has = |text: &str| has_pseudo(text, pseudo);
        self.every |= has(&compound.nested);
        if !has(&compound.own) {
            return;
        }
        let simple = compound.own.find(['.', '#', ':']).unwrap_or_default();
        let (name, rest) = compound.own.split_at(simple);
        let class = rest
            .split(['#', ':'])
            .find_map(|part| part.split('.').nth(1));
        let named = !name.is_empty()
            && name
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || letter == '-');
        match class {
            Some(class) => self.classes.push(class.to_owned()),
            None if named => self.names.push(name.to_owned()),
            None => self.every = true,
        }
    }

    fn covers<D: LayoutDom<NodeId = NodeId>>(&self, dom: &D, node: NodeId) -> bool {
        let Some(name) = dom.element_name(node) else {
            return false;
        };
        let listed =
            |list: &[String], text: &str| list.iter().any(|one| one.eq_ignore_ascii_case(text));
        self.every
            || listed(&self.names, &name.local)
            || (!self.classes.is_empty()
                && dom
                    .attribute(node, &Namespace::from(""), &LocalName::from("class"))
                    .is_some_and(|classes| {
                        classes
                            .split_ascii_whitespace()
                            .any(|class| listed(&self.classes, class))
                    }))
    }
}

impl Dependencies {
    pub(super) fn new(styles: &StyleSet) -> Self {
        let mut result = Self {
            hover: Reach::default(),
            focus: Reach::default(),
        };
        for rule in styles.rules() {
            let selector = rule.selector_text();
            if selector.contains('\\') || selector.contains("/*") {
                result.hover.every = true;
                result.focus.every = true;
                continue;
            }
            for compound in compounds(&selector) {
                result.hover.note(&compound, ":hover");
                result.focus.note(&compound, ":focus");
            }
        }
        result
    }
}

impl OwnedLayout {
    pub(crate) fn set_interaction<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        hovered: Option<NodeId>,
        focused: Option<NodeId>,
    ) -> bool {
        let restyle = self.note_interaction(dom, hovered, focused);
        self.style_resolve_us = 0;
        self.layout_with_text_us = 0;
        self.content_extent_us = 0;
        if !restyle {
            return false;
        }

        self.update_style(dom, &[]);
        if self
            .style
            .restyled_elements()
            .is_some_and(std::collections::HashSet::is_empty)
        {
            return false;
        }
        if self.retain_layout(dom, &[]) {
            return self.borrowed_work.restyled_nodes > 0;
        }
        self.layout_resolved(dom, &[]);
        true
    }

    pub(crate) fn note_interaction<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        hovered: Option<NodeId>,
        focused: Option<NodeId>,
    ) -> bool {
        self.hovered = hovered;
        self.focused = focused;
        let live = |node: Option<NodeId>| node.filter(|node| dom.is_live(*node));
        let Dependencies { hover, focus } = &self.interaction_dependencies;
        let over: Vec<_> = std::iter::successors(live(hovered), |node| dom.parent(*node))
            .filter(|node| hover.covers(dom, *node))
            .collect();
        let holding: Vec<_> = live(focused)
            .filter(|node| focus.covers(dom, *node))
            .into_iter()
            .collect();
        let mut changed = false;
        for (held, next, pseudo) in [
            (&mut self.marked_hovered, over, StatePseudoClass::Hover),
            (&mut self.marked_focused, holding, StatePseudoClass::Focus),
        ] {
            for node in held.iter().filter(|node| !next.contains(node)) {
                changed |= self.interactions.set(*node, pseudo, false);
            }
            for node in &next {
                changed |= self.interactions.set(*node, pseudo, true);
            }
            *held = next;
        }
        changed
    }
}

#[cfg(test)]
mod tests;
