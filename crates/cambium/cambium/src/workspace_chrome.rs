use crate::el;

pub const INSTRUMENT_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/instrument.css"));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkspacePaneStatus {
    pub active: bool,
    pub selected: bool,
    pub dirty: bool,
    pub loading: bool,
}

pub fn workspace_pane_header<State: 'static>(
    title: impl Into<String>,
    context: impl Into<String>,
    status: WorkspacePaneStatus,
    actions: crate::TitleBarSlot<State>,
) -> crate::TitleBarSlot<State> {
    let words: Vec<crate::TitleBarSlot<State>> = [
        (status.active, "active", "Active pane"),
        (status.selected, "selected", "Selected material"),
        (status.dirty, "dirty", "Unsaved changes"),
        (status.loading, "loading", "Loading"),
    ]
    .into_iter()
    .filter(|(present, _, _)| *present)
    .map(|(_, kind, label)| {
        Box::new(
            el("span", label)
                .attr("class", "workspace-pane-state")
                .attr("data-state", kind),
        ) as crate::TitleBarSlot<State>
    })
    .collect();
    Box::new(
        el(
            "header",
            (
                el(
                    "div",
                    (
                        el("h2", title.into()).attr("class", "workspace-pane-title"),
                        el("p", context.into()).attr("class", "workspace-pane-context"),
                    ),
                )
                .attr("class", "workspace-pane-heading"),
                el("div", words).attr("class", "workspace-pane-states"),
                el("div", actions).attr("class", "workspace-pane-actions"),
            ),
        )
        .attr("class", "workspace-pane-header")
        .attr("data-active", if status.active { "true" } else { "false" })
        .attr(
            "data-selected",
            if status.selected { "true" } else { "false" },
        )
        .attr("aria-busy", if status.loading { "true" } else { "false" }),
    )
}
