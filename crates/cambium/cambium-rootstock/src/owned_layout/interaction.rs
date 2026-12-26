use super::*;
use genet_livery::StatePseudoClass;

/// What a person does with a page, as far as a sheet can ask.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Interaction {
    /// The innermost element under the pointer. It and all that holds it match `:hover`.
    pub hovered: Option<NodeId>,
    /// The innermost element that is held down. It and all that holds it match `:active`.
    pub pressed: Option<NodeId>,
    /// What has the focus. It matches `:focus`, and with all that holds it `:focus-within`.
    pub focused: Option<NodeId>,
    /// Whether what has the focus shows it, and matches `:focus-visible`.
    pub focus_shows: bool,
}

/// The states that a person puts an element in, and how a sheet asks for them.
const STATES: [(StatePseudoClass, &str); 5] = [
    (StatePseudoClass::Hover, ":hover"),
    (StatePseudoClass::Active, ":active"),
    (StatePseudoClass::Focus, ":focus"),
    (StatePseudoClass::FocusVisible, ":focus-visible"),
    (StatePseudoClass::FocusWithin, ":focus-within"),
];

/// The elements that now have each of [`STATES`], where a sheet asks.
pub(super) type Marked = [Vec<NodeId>; STATES.len()];

/// Where a sheet asks for a state.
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

/// Where a sheet asks for each of [`STATES`].
#[derive(Default)]
pub(super) struct Dependencies([Reach; STATES.len()]);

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
        let mut result = Self::default();
        for rule in styles.rules() {
            let selector = rule.selector_text();
            if selector.contains('\\') || selector.contains("/*") {
                result.0.iter_mut().for_each(|reach| reach.every = true);
                continue;
            }
            for compound in compounds(&selector) {
                for (reach, (_, pseudo)) in result.0.iter_mut().zip(STATES) {
                    reach.note(&compound, pseudo);
                }
            }
        }
        result
    }
}

impl OwnedLayout {
    pub(crate) fn set_interaction<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        interaction: Interaction,
    ) -> bool {
        let restyle = self.note_interaction(dom, interaction);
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
        interaction: Interaction,
    ) -> bool {
        self.interaction = interaction;
        let Interaction {
            hovered,
            pressed,
            focused,
            focus_shows,
        } = interaction;
        let live = |node: Option<NodeId>| node.filter(|node| dom.is_live(*node));
        let around = |node| std::iter::successors(live(node), |node| dom.parent(*node)).collect();
        let alone = |node| live(node).into_iter().collect();
        let having: Marked = [
            around(hovered),
            around(pressed),
            alone(focused),
            alone(focused.filter(|_| focus_shows)),
            around(focused),
        ];
        let mut changed = false;
        for (at, mut next) in having.into_iter().enumerate() {
            let (state, _) = STATES[at];
            next.retain(|node| self.interaction_dependencies.0[at].covers(dom, *node));
            for node in self.marked[at].iter().filter(|node| !next.contains(node)) {
                changed |= self.interactions.set(*node, state, false);
            }
            for node in &next {
                changed |= self.interactions.set(*node, state, true);
            }
            self.marked[at] = next;
        }
        changed
    }
}

#[cfg(test)]
mod tests;
