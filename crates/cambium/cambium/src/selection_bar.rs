use std::rc::Rc;

use crate::runner::ItemFocus;
use crate::{
    GenetCtx, GenetElement, ListAxis, ListNavigation, View, el, on_click, on_key, request_focus,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionItem {
    pub id: String,
    pub label: String,
    pub disabled: bool,
    pub disabled_reason: Option<String>,
    pub panel_id: Option<String>,
}

impl SelectionItem {
    pub fn new(label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            id: label.clone(),
            label,
            disabled: false,
            disabled_reason: None,
            panel_id: None,
        }
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    pub fn controls(mut self, panel_id: impl Into<String>) -> Self {
        self.panel_id = Some(panel_id.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        if !disabled {
            self.disabled_reason = None;
        }
        self
    }

    pub fn disabled_because(mut self, reason: impl Into<String>) -> Self {
        self.disabled = true;
        self.disabled_reason = Some(reason.into());
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionState {
    pub active: usize,
    pub selected: Vec<usize>,
    pub label: String,
    pub id: String,
    /// Asks for the focus on the active item. Keys move it by themselves.
    pub focus_active: bool,
}

impl SelectionState {
    pub fn single(selected: usize) -> Self {
        Self {
            active: selected,
            selected: vec![selected],
            label: "Selection".into(),
            id: "cambium-selection".into(),
            focus_active: false,
        }
    }

    pub fn multiple(selected: impl IntoIterator<Item = usize>) -> Self {
        let mut unique = Vec::new();
        for index in selected {
            if !unique.contains(&index) {
                unique.push(index);
            }
        }
        Self {
            active: unique.first().copied().unwrap_or(0),
            selected: unique,
            label: "Filters".into(),
            id: "cambium-selection".into(),
            focus_active: false,
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    pub fn is_selected(&self, index: usize) -> bool {
        self.selected.contains(&index)
    }

    fn select_one(&mut self, index: usize) {
        self.selected.clear();
        self.selected.push(index);
    }

    fn toggle(&mut self, index: usize) {
        if let Some(position) = self.selected.iter().position(|selected| *selected == index) {
            self.selected.remove(position);
        } else {
            self.selected.push(index);
            self.selected.sort_unstable();
        }
    }
}

impl Default for SelectionState {
    fn default() -> Self {
        Self::single(0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Orientation {
    #[default]
    Horizontal,
    Vertical,
}

impl Orientation {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Horizontal => "horizontal",
            Self::Vertical => "vertical",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabActivation {
    #[default]
    Automatic,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionBarKind {
    Tabs { activation: TabActivation },
    Segmented,
    FilterChips,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionBarConfig {
    pub kind: SelectionBarKind,
    pub orientation: Orientation,
}

impl SelectionBarConfig {
    pub fn tabs(activation: TabActivation) -> Self {
        Self {
            kind: SelectionBarKind::Tabs { activation },
            orientation: Orientation::Horizontal,
        }
    }

    pub fn segmented() -> Self {
        Self {
            kind: SelectionBarKind::Segmented,
            orientation: Orientation::Horizontal,
        }
    }

    pub fn filter_chips() -> Self {
        Self {
            kind: SelectionBarKind::FilterChips,
            orientation: Orientation::Horizontal,
        }
    }

    pub fn vertical(mut self) -> Self {
        self.orientation = Orientation::Vertical;
        self
    }
}

pub fn selection_bar(
    state: &SelectionState,
    items: &[SelectionItem],
    config: SelectionBarConfig,
) -> impl View<SelectionState, (), GenetCtx, Element = GenetElement> + use<> {
    let usable: Rc<[bool]> = items.iter().map(|item| !item.disabled).collect();
    let active = nearest_usable(state.active, &usable);
    // Tab stops at the selected one, and among chips at the last one that was used.
    let stop = match config.kind {
        SelectionBarKind::FilterChips => active,
        _ => {
            let selected = state.selected.first().copied();
            selected
                .filter(|&index| usable.get(index) == Some(&true))
                .or(active)
        },
    };
    let navigation = ListNavigation::new(items.len())
        .wrapping()
        .with_axis(config.axis());
    let children: Vec<_> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let selected = state.is_selected(index);
            let reason = item.disabled_reason.as_ref().map(|reason| {
                el::<_, SelectionState, ()>("span", reason.clone())
                    .attr("class", "selection-disabled-reason")
                    .attr("aria-hidden", "true")
            });
            let mut item_view = el::<_, SelectionState, ()>(
                "div",
                (
                    el::<_, SelectionState, ()>("span", item.label.clone())
                        .attr("class", "selection-label"),
                    reason,
                ),
            )
            .attr("id", item_dom_id(state, item))
            .attr(
                "class",
                if selected {
                    "selection-item selected"
                } else {
                    "selection-item"
                },
            )
            .attr("role", config.item_role())
            .attr("tabindex", if stop == Some(index) { "0" } else { "-1" })
            .attr(
                "aria-disabled",
                if item.disabled { "true" } else { "false" },
            );
            match config.kind {
                SelectionBarKind::Tabs { .. } => {
                    item_view =
                        item_view.attr("aria-selected", if selected { "true" } else { "false" });
                    if let Some(panel_id) = &item.panel_id {
                        item_view = item_view.attr("aria-controls", panel_id.clone());
                    }
                },
                SelectionBarKind::Segmented => {
                    item_view =
                        item_view.attr("aria-checked", if selected { "true" } else { "false" });
                },
                SelectionBarKind::FilterChips => {
                    item_view =
                        item_view.attr("aria-pressed", if selected { "true" } else { "false" });
                },
            }
            if let Some(reason) = &item.disabled_reason {
                item_view = item_view.attr("aria-description", reason.clone());
            }

            let disabled = item.disabled;
            let kind = config.kind;
            let item_view = on_click(item_view, move |state: &mut SelectionState, _| {
                if !disabled {
                    state.active = index;
                    state.focus_active = false;
                    activate(state, index, kind);
                }
            });
            let usable = usable.clone();
            let item_view = on_key(item_view, move |state: &mut SelectionState, event| {
                let role = config.item_role();
                if event.presses() {
                    if !disabled {
                        state.active = index;
                        activate(state, index, kind);
                    }
                } else {
                    let next = navigation.go(&event, Some(index), |index| usable[index]);
                    let Some(next) = next.filter(|next| usable[*next]) else {
                        return;
                    };
                    state.active = next;
                    if automatically_selects(kind) {
                        state.select_one(next);
                        event
                            .prop
                            .request_item_focus(ItemFocus::Selected(role, next));
                    } else {
                        event.prop.request_item_focus(ItemFocus::At(role, next));
                    }
                }
                state.focus_active = false;
                event.prevent_default();
            })
            .focusable(!disabled);
            request_focus(
                item_view,
                state.focus_active && active == Some(index) && !disabled,
            )
        })
        .collect();

    el::<_, SelectionState, ()>("div", children)
        .attr("id", state.id.clone())
        .attr("class", config.root_class())
        .attr("role", config.root_role())
        .attr("aria-label", state.label.clone())
        .attr("aria-orientation", config.orientation.as_str())
}

pub fn tab_bar(
    state: &SelectionState,
    items: &[SelectionItem],
    activation: TabActivation,
) -> impl View<SelectionState, (), GenetCtx, Element = GenetElement> + use<> {
    selection_bar(state, items, SelectionBarConfig::tabs(activation))
}

pub fn segmented_control(
    state: &SelectionState,
    items: &[SelectionItem],
) -> impl View<SelectionState, (), GenetCtx, Element = GenetElement> + use<> {
    selection_bar(state, items, SelectionBarConfig::segmented())
}

pub fn filter_chips(
    state: &SelectionState,
    items: &[SelectionItem],
) -> impl View<SelectionState, (), GenetCtx, Element = GenetElement> + use<> {
    selection_bar(state, items, SelectionBarConfig::filter_chips())
}

impl SelectionBarConfig {
    fn root_role(self) -> &'static str {
        match self.kind {
            SelectionBarKind::Tabs { .. } => "tablist",
            SelectionBarKind::Segmented => "radiogroup",
            SelectionBarKind::FilterChips => "toolbar",
        }
    }

    fn item_role(self) -> &'static str {
        match self.kind {
            SelectionBarKind::Tabs { .. } => "tab",
            SelectionBarKind::Segmented => "radio",
            SelectionBarKind::FilterChips => "button",
        }
    }

    /// Any arrow key goes through segments, as through radio buttons.
    fn axis(self) -> ListAxis {
        match (self.kind, self.orientation) {
            (SelectionBarKind::Segmented, _) => ListAxis::Both,
            (_, Orientation::Horizontal) => ListAxis::Horizontal,
            (_, Orientation::Vertical) => ListAxis::Vertical,
        }
    }

    fn root_class(self) -> &'static str {
        match self.kind {
            SelectionBarKind::Tabs { .. } => "selection-bar tab-bar",
            SelectionBarKind::Segmented => "selection-bar segmented-control",
            SelectionBarKind::FilterChips => "selection-bar filter-chips",
        }
    }
}

fn activate(state: &mut SelectionState, index: usize, kind: SelectionBarKind) {
    match kind {
        SelectionBarKind::Tabs { .. } | SelectionBarKind::Segmented => state.select_one(index),
        SelectionBarKind::FilterChips => state.toggle(index),
    }
}

fn automatically_selects(kind: SelectionBarKind) -> bool {
    matches!(
        kind,
        SelectionBarKind::Tabs {
            activation: TabActivation::Automatic
        } | SelectionBarKind::Segmented
    )
}

fn nearest_usable(active: usize, usable: &[bool]) -> Option<usize> {
    let mut found = (0..usable.len()).filter(|index| usable[*index]);
    found
        .clone()
        .find(|index| *index >= active)
        .or_else(|| found.next())
}

fn item_dom_id(state: &SelectionState, item: &SelectionItem) -> String {
    let fragment: String = item
        .id
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '-'
            }
        })
        .collect();
    format!("{}-item-{fragment}", state.id)
}

#[cfg(test)]
#[path = "selection_bar/tests.rs"]
mod tests;
