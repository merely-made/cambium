use crate::pod::GenetElement;
use crate::{GenetCtx, Key, NamedKey, View, el, on_click, on_key};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectState {
    pub selected: usize,
    pub open: bool,
    pub label: String,
}

impl SelectState {
    pub fn new(selected: usize) -> Self {
        Self {
            selected,
            open: false,
            label: "Options".into(),
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn label<'a>(&self, options: &[&'a str]) -> &'a str {
        options.get(self.selected).copied().unwrap_or("")
    }
}

impl Default for SelectState {
    fn default() -> Self {
        Self::new(0)
    }
}

pub fn select(
    state: &SelectState,
    options: &[&str],
) -> impl View<SelectState, (), GenetCtx, Element = GenetElement> + use<> {
    let toggle: fn(&mut SelectState, crate::PointerClick) = |s, _| s.open = !s.open;
    let box_view = on_click(
        el::<_, SelectState, ()>("div", state.label(options).to_string())
            .attr("class", "select-box"),
        toggle,
    );

    let list = state.open.then(|| {
        let items: Vec<_> = options
            .iter()
            .enumerate()
            .map(|(i, label)| {
                on_click(
                    el::<_, SelectState, ()>("div", label.to_string())
                        .attr("class", "select-option")
                        .attr("role", "option")
                        .attr(
                            "aria-selected",
                            if i == state.selected { "true" } else { "false" },
                        ),
                    move |s: &mut SelectState, _| {
                        s.selected = i;
                        s.open = false;
                    },
                )
            })
            .collect();
        el::<_, SelectState, ()>("div", items)
            .attr("class", "select-list")
            .attr("role", "listbox")
            .attr("style", "position: absolute; top: 100%; left: 0;")
    });

    let len = options.len();
    on_key(
        el::<_, SelectState, ()>("div", (box_view, list))
            .attr("class", "select")
            .attr("role", "combobox")
            .attr("aria-label", state.label.clone())
            .attr("aria-expanded", if state.open { "true" } else { "false" })
            .attr("tabindex", "0")
            .attr("style", "position: relative;"),
        move |s: &mut SelectState, event| {
            let handled = match &event.key {
                Key::Named(NamedKey::ArrowDown) if len > 0 => {
                    s.selected = (s.selected + 1).min(len - 1);
                    s.open = true;
                    true
                },
                Key::Named(NamedKey::ArrowUp) if len > 0 => {
                    s.selected = s.selected.saturating_sub(1).min(len - 1);
                    s.open = true;
                    true
                },
                Key::Named(NamedKey::Home) if len > 0 => {
                    s.selected = 0;
                    s.open = true;
                    true
                },
                Key::Named(NamedKey::End) if len > 0 => {
                    s.selected = len - 1;
                    s.open = true;
                    true
                },
                Key::Named(NamedKey::Enter | NamedKey::Space) => {
                    s.open = !s.open;
                    true
                },
                Key::Named(NamedKey::Escape) if s.open => {
                    s.open = false;
                    true
                },
                _ => false,
            };
            if handled {
                event.prevent_default();
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_reads_selected_or_empty() {
        let opts = ["red", "green", "blue"];
        assert_eq!(SelectState::new(1).label(&opts), "green");
        assert_eq!(SelectState::new(9).label(&opts), "");
        assert_eq!(SelectState::new(0).label(&[]), "");
    }
}
