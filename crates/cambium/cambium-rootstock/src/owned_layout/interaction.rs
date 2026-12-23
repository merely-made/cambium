use super::*;
use genet_livery::StatePseudoClass;

pub(super) struct Dependencies {
    hover: bool,
    focus: bool,
}

impl Dependencies {
    pub(super) fn new(styles: &StyleSet) -> Self {
        let mut result = Self {
            hover: false,
            focus: false,
        };
        for rule in styles.rules() {
            let selector = rule.selector_text().to_ascii_lowercase();
            let ambiguous = selector.contains('\\') || selector.contains("/*");
            result.hover |= ambiguous || selector.contains(":hover");
            result.focus |= ambiguous || selector.contains(":focus");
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
        let restyle = self.note_interaction(hovered, focused);
        self.style_resolve_us = 0;
        self.layout_with_text_us = 0;
        self.content_extent_us = 0;
        if !restyle {
            return false;
        }

        self.update_style(dom, &[]);
        if self.style.restyled_elements().is_some_and(std::collections::HashSet::is_empty) {
            return false;
        }
        if self.retain_layout(dom, &[]) {
            return self.borrowed_work.restyled_nodes > 0;
        }
        self.layout_resolved(dom);
        true
    }

    pub(crate) fn note_interaction(
        &mut self,
        hovered: Option<NodeId>,
        focused: Option<NodeId>,
    ) -> bool {
        let mut changed = false;
        let mut needs_styles = false;
        for (previous, next, pseudo, dependent) in [
            (
                self.hovered,
                hovered,
                StatePseudoClass::Hover,
                self.interaction_dependencies.hover,
            ),
            (
                self.focused,
                focused,
                StatePseudoClass::Focus,
                self.interaction_dependencies.focus,
            ),
        ] {
            if previous != next {
                needs_styles |= dependent;
                if let Some(old) = previous {
                    changed |= self.interactions.set(old, pseudo, false);
                }
                if let Some(next) = next {
                    changed |= self.interactions.set(next, pseudo, true);
                }
            }
        }
        self.hovered = hovered;
        self.focused = focused;
        changed && needs_styles
    }
}

#[cfg(test)]
mod tests;
