use crate::{AnyView, GenetCtx, GenetElement, OptionalAction, PointerClick, clickable, el};

pub type ShellSlot<State, Action = ()> = Box<dyn AnyView<State, Action, GenetCtx, GenetElement>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellDensity {
    Tiny,
    Compact,
    Regular,
    Wide,
}

impl ShellDensity {
    pub fn for_width(width: f32, zoom: f32) -> Self {
        let width = width / zoom.max(0.1);
        if width < 300.0 {
            Self::Tiny
        } else if width < 540.0 {
            Self::Compact
        } else if width <= 700.0 {
            Self::Regular
        } else {
            Self::Wide
        }
    }

    pub fn is_compact(self) -> bool {
        matches!(self, Self::Tiny | Self::Compact)
    }
}

pub struct ShellMetrics;

impl ShellMetrics {
    pub const ACTIVITY_RAIL_WIDTH: f32 = 56.0;
    pub const DOCUMENT_NAV_WIDTH: f32 = 144.0;
    pub const DOCUMENT_ROW_HEIGHT: f32 = 26.0;
    pub const DOCUMENT_RAIL_MAX_WIDTH: f32 = 120.0;
    pub const INTERFACE_FONT_SIZE: f32 = 13.0;
    pub const LABEL_FONT_SIZE: f32 = 12.0;

    pub fn toolbar_height(zoom: f32) -> f32 {
        24.0 + 16.0 * zoom
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ShellControl {
    pub disabled: bool,
    pub pressed: Option<bool>,
    pub expanded: Option<bool>,
}

pub fn shell_control<State, Action, OA, F>(
    label: impl Into<String>,
    accessible_name: impl Into<String>,
    state: ShellControl,
    handler: F,
) -> ShellSlot<State, Action>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action> + 'static,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
    shell_button(
        Box::new(el("span", label.into())),
        accessible_name.into(),
        "shell-control",
        state,
        handler,
    )
}

pub fn shell_face_control<State, Action, OA, F>(
    face: String,
    label: impl Into<String>,
    accessible_name: impl Into<String>,
    state: ShellControl,
    handler: F,
) -> ShellSlot<State, Action>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action> + 'static,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
    shell_button(
        Box::new(el(
            "span",
            (crate::face::<State, Action>(face), el("span", label.into())),
        )),
        accessible_name.into(),
        "shell-control",
        state,
        handler,
    )
}

fn shell_button<State, Action, OA, F>(
    content: ShellSlot<State, Action>,
    accessible_name: String,
    class: &'static str,
    state: ShellControl,
    handler: F,
) -> ShellSlot<State, Action>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action> + 'static,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
    let mut view = el::<_, State, Action>("button", content)
        .attr("class", class)
        .attr("aria-label", accessible_name)
        .attr(
            "aria-disabled",
            if state.disabled { "true" } else { "false" },
        );
    if let Some(pressed) = state.pressed {
        view = view.attr("aria-pressed", if pressed { "true" } else { "false" });
    }
    if let Some(expanded) = state.expanded {
        view = view.attr("aria-expanded", if expanded { "true" } else { "false" });
    }
    if state.disabled {
        view = view.attr("disabled", "");
    }
    if state.disabled {
        Box::new(view)
    } else {
        Box::new(clickable(view, handler))
    }
}

pub fn shell_activity_control<State, Action, OA, F>(
    mark: impl Into<String>,
    label: impl Into<String>,
    accessible_name: impl Into<String>,
    state: ShellControl,
    handler: F,
) -> ShellSlot<State, Action>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action> + 'static,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
    let mark = mark.into();
    let kind = match mark.as_str() {
        "▤" => "read",
        "◇" => "map",
        "ⓘ" => "inspect",
        "↶" => "trail",
        "⌕" => "search",
        "▥" => "tabs",
        "⌖" => "fit",
        _ => "custom",
    };
    let parts = (0..5)
        .map(|part| {
            el::<_, State, Action>("span", ())
                .attr("class", format!("shell-icon-part shell-icon-part-{part}"))
        })
        .collect::<Vec<_>>();
    shell_button(
        Box::new(
            el(
                "span",
                (
                    el("span", parts)
                        .attr("class", format!("shell-activity-mark shell-mark-{kind}"))
                        .attr("aria-hidden", "true"),
                    el("span", label.into()).attr("class", "shell-activity-caption"),
                ),
            )
            .attr("class", "shell-activity-content"),
        ),
        accessible_name.into(),
        "shell-control shell-activity-control",
        state,
        handler,
    )
}

pub fn shell_activity_rail<State: 'static, Action: 'static>(
    projections: Vec<ShellSlot<State, Action>>,
    tools: Vec<ShellSlot<State, Action>>,
    utilities: Vec<ShellSlot<State, Action>>,
) -> ShellSlot<State, Action> {
    Box::new(
        el(
            "nav",
            (
                el("div", projections).attr("class", "shell-activity-projections"),
                el("div", tools).attr("class", "shell-activity-tools"),
                el("div", utilities).attr("class", "shell-activity-utilities"),
            ),
        )
        .attr("class", "cambium-activity-rail")
        .attr("aria-label", "Views and tools"),
    )
}

pub fn shell_document_rail<State: 'static, Action: 'static>(
    groups: Vec<(String, Vec<ShellSlot<State, Action>>)>,
) -> ShellSlot<State, Action> {
    let groups = groups
        .into_iter()
        .map(|(label, tabs)| {
            el(
                "div",
                (
                    el("div", label.clone()).attr("class", "shell-document-group-title"),
                    tabs,
                ),
            )
            .attr("class", "shell-document-group")
            .attr("role", "group")
            .attr("aria-label", label)
        })
        .collect::<Vec<_>>();
    Box::new(
        el("nav", groups)
            .attr("class", "cambium-shell-documents")
            .attr("aria-label", "Reading tiles"),
    )
}

pub fn shell_toolbar<State: 'static, Action: 'static>(
    label: impl Into<String>,
    leading: Vec<ShellSlot<State, Action>>,
    location: ShellSlot<State, Action>,
    trailing: Vec<ShellSlot<State, Action>>,
) -> ShellSlot<State, Action> {
    Box::new(
        el(
            "div",
            (
                el("div", leading).attr("class", "shell-leading"),
                el("div", location).attr("class", "shell-location"),
                el("div", trailing).attr("class", "shell-trailing"),
            ),
        )
        .attr("class", "cambium-shell-toolbar")
        .attr("role", "group")
        .attr("aria-label", label.into()),
    )
}

pub fn shell_popup<State: 'static, Action: 'static>(
    label: impl Into<String>,
    rows: Vec<ShellSlot<State, Action>>,
) -> ShellSlot<State, Action> {
    Box::new(
        el("div", rows)
            .attr("class", "shell-popup")
            .attr("role", "group")
            .attr("aria-label", label.into()),
    )
}

pub fn shell_source_binding<State, Action, OA, F>(
    mode: impl Into<String>,
    source: impl Into<String>,
    available: bool,
    expanded: bool,
    choices: Vec<ShellSlot<State, Action>>,
    disclose: F,
) -> ShellSlot<State, Action>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action> + 'static,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
    let mode = mode.into();
    let source = source.into();
    let summary = shell_button(
        Box::new(
            el(
                "span",
                (
                    el(
                        "span",
                        (
                            el("span", mode.clone()).attr("class", "shell-binding-mode"),
                            el("span", source.clone()).attr("class", "shell-binding-source"),
                        ),
                    )
                    .attr("class", "shell-binding-summary"),
                    el("span", if expanded { "Close" } else { "Change" })
                        .attr("class", "shell-binding-affordance")
                        .attr("aria-hidden", "true"),
                ),
            )
            .attr("class", "shell-binding-content"),
        ),
        format!("Pane source: {mode}: {source}"),
        "shell-control shell-binding-control",
        ShellControl {
            expanded: Some(expanded),
            ..Default::default()
        },
        disclose,
    );
    let mut children = vec![summary];
    if expanded {
        children.push(shell_popup("Choose pane source", choices));
    }
    Box::new(
        el("div", children)
            .attr("class", "cambium-source-binding")
            .attr(
                "data-source-available",
                if available { "true" } else { "false" },
            ),
    )
}

pub fn shell_navigation_item<State, Action, OA, F>(
    title: impl Into<String>,
    detail: impl Into<String>,
    state: ShellControl,
    activate: F,
) -> ShellSlot<State, Action>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action> + 'static,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
    let title = title.into();
    let detail = detail.into();
    shell_button(
        Box::new(
            el(
                "span",
                (
                    el("span", title.clone()).attr("class", "shell-navigation-title"),
                    el("span", detail.clone()).attr("class", "shell-navigation-detail"),
                ),
            )
            .attr("class", "shell-navigation-content"),
        ),
        format!("{detail}: {title}"),
        "shell-control shell-navigation-item",
        state,
        activate,
    )
}

pub fn shell_projection_switch<State, Action, OA, F>(
    map_active: bool,
    compact: bool,
    activate: F,
) -> ShellSlot<State, Action>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action> + 'static,
    F: Fn(&mut State, bool) -> OA + Clone + 'static,
{
    let mut controls = Vec::new();
    for (label, map) in [("Map", true), ("Read", false)] {
        if compact && map == map_active {
            continue;
        }
        let activate = activate.clone();
        controls.push(shell_control(
            label,
            label,
            ShellControl {
                pressed: (!compact).then_some(map_active == map),
                ..Default::default()
            },
            move |state, _| activate(state, map),
        ));
    }
    Box::new(
        el("div", controls)
            .attr("class", "shell-projections")
            .attr("role", "group")
            .attr("aria-label", "Document projection"),
    )
}

pub const SHELL_CSS: &str = concat!(
    include_str!(concat!(env!("OUT_DIR"), "/shell.css")),
    include_str!(concat!(env!("OUT_DIR"), "/radio.css")),
);

#[cfg(test)]
mod tests;
