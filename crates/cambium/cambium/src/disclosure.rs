use std::hash::Hash;

use meristem::ViewSequence;

use crate::tree::sanitize;
use crate::{El, GenetCtx, GenetElement, Keyed, View, el, focusable, on_click};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisclosureState {
    pub id: String,
    pub label: String,
    pub expanded: bool,
    pub disabled: bool,
}

impl Default for DisclosureState {
    fn default() -> Self {
        Self::new("cambium-disclosure", "Details")
    }
}

pub fn disclosure<State, Action, Content, Toggle>(
    state: &DisclosureState,
    content: Content,
    on_toggle: Toggle,
) -> impl View<State, Action, GenetCtx, Element = GenetElement> + use<State, Action, Content, Toggle>
where
    State: 'static,
    Action: 'static,
    Content: ViewSequence<State, Action, GenetCtx, GenetElement>,
    Toggle: Fn(&mut State) + 'static,
{
    disclosure_with(state, state.label.clone(), content, on_toggle)
}

pub fn disclosure_with<State, Action, Trigger, Content, Toggle>(
    state: &DisclosureState,
    trigger: Trigger,
    content: Content,
    on_toggle: Toggle,
) -> impl View<State, Action, GenetCtx, Element = GenetElement>
+ use<State, Action, Trigger, Content, Toggle>
where
    State: 'static,
    Action: 'static,
    Trigger: ViewSequence<State, Action, GenetCtx, GenetElement>,
    Content: ViewSequence<State, Action, GenetCtx, GenetElement>,
    Toggle: Fn(&mut State) + 'static,
{
    let trigger_id = format!("{}-trigger", state.id);
    let panel_id = format!("{}-panel", state.id);
    let mut control = el::<_, State, Action>("button", trigger)
        .attr("id", trigger_id.clone())
        .attr("class", "disclosure-trigger")
        .attr("type", "button");
    if state.disabled {
        control = control.attr("disabled", "");
    }
    let control = disclosure_control(
        control,
        Some(panel_id.clone()),
        state.expanded,
        state.disabled,
        on_toggle,
    );
    let mut panel = el::<_, State, Action>("div", content)
        .attr("id", panel_id)
        .attr("class", "disclosure-panel")
        .attr("aria-labelledby", trigger_id);
    if !state.expanded {
        panel = panel.attr("hidden", "true");
    }
    el::<_, State, Action>("div", (control, panel))
        .attr("id", state.id.clone())
        .attr("class", "disclosure")
}

pub fn disclosure_trigger<State, Action, Label, Toggle>(
    label: Label,
    expanded: bool,
    on_toggle: Toggle,
) -> impl View<State, Action, GenetCtx, Element = GenetElement> + use<State, Action, Label, Toggle>
where
    State: 'static,
    Action: 'static,
    Label: ViewSequence<State, Action, GenetCtx, GenetElement>,
    Toggle: Fn(&mut State) + 'static,
{
    let control = el::<_, State, Action>("button", label)
        .attr("class", "disclosure-trigger")
        .attr("type", "button")
        .attr("aria-expanded", if expanded { "true" } else { "false" });
    disclosure_control(control, None, expanded, false, on_toggle)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccordionMode {
    Single,
    #[default]
    Multiple,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccordionConfig {
    pub heading_level: u8,
    pub panel_regions: bool,
}

impl Default for AccordionConfig {
    fn default() -> Self {
        Self {
            heading_level: 3,
            panel_regions: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccordionState<Id> {
    pub id: String,
    pub label: String,
    pub expanded: Vec<Id>,
    pub mode: AccordionMode,
    pub collapsible: bool,
}

impl<Id> Default for AccordionState<Id> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccordionItem<Id> {
    pub id: Id,
    pub dom_id: String,
    pub label: String,
    pub body: String,
}

pub fn accordion<State, Action, Id, Toggle>(
    state: &AccordionState<Id>,
    items: &[AccordionItem<Id>],
    config: AccordionConfig,
    on_toggle: Toggle,
) -> impl View<State, Action, GenetCtx, Element = GenetElement> + use<State, Action, Id, Toggle>
where
    State: 'static,
    Action: 'static,
    Id: Clone + Eq + Hash + 'static,
    Toggle: Fn(&mut State, Id) + Clone + 'static,
{
    accordion_with(state, items, config, |item| item.body.clone(), on_toggle)
}

pub fn accordion_with<State, Action, Id, Content, Render, Toggle>(
    state: &AccordionState<Id>,
    items: &[AccordionItem<Id>],
    config: AccordionConfig,
    render: Render,
    on_toggle: Toggle,
) -> impl View<State, Action, GenetCtx, Element = GenetElement>
+ use<State, Action, Id, Content, Render, Toggle>
where
    State: 'static,
    Action: 'static,
    Id: Clone + Eq + Hash + 'static,
    Content: ViewSequence<State, Action, GenetCtx, GenetElement>,
    Render: Fn(&AccordionItem<Id>) -> Content,
    Toggle: Fn(&mut State, Id) + Clone + 'static,
{
    let heading_level = config.heading_level.clamp(1, 6).to_string();
    let children: Vec<_> = items
        .iter()
        .cloned()
        .map(|item| {
            let expanded = state.is_expanded(&item.id);
            let trigger_id = format!("{}-item-{}-trigger", state.id, sanitize(&item.dom_id));
            let panel_id = format!("{}-item-{}-panel", state.id, sanitize(&item.dom_id));
            let disabled = expanded && state.mode == AccordionMode::Single && !state.collapsible;
            let control = el::<_, State, Action>("button", item.label.clone())
                .attr("id", trigger_id.clone())
                .attr("class", "accordion-trigger")
                .attr("type", "button");
            let toggle_id = item.id.clone();
            let on_toggle = on_toggle.clone();
            let control = disclosure_control(
                control,
                Some(panel_id.clone()),
                expanded,
                // The one panel that has to stay open can be reached all the same.
                disabled,
                move |state: &mut State| on_toggle(state, toggle_id.clone()),
            );
            let heading = el::<_, State, Action>("div", control)
                .attr("class", "accordion-heading")
                .attr("role", "heading")
                .attr("aria-level", heading_level.clone());
            let mut panel = el::<_, State, Action>("div", render(&item))
                .attr("id", panel_id)
                .attr("class", "accordion-panel")
                .attr("aria-labelledby", trigger_id);
            if config.panel_regions {
                panel = panel.attr("role", "region");
            }
            if !expanded {
                panel = panel.attr("hidden", "true");
            }
            let section =
                el::<_, State, Action>("section", (heading, panel)).attr("class", "accordion-item");
            (item.id, section)
        })
        .collect();

    el::<_, State, Action>("div", Keyed::new(children))
        .attr("id", state.id.clone())
        .attr("class", "accordion")
        .attr("role", "group")
        .attr("aria-label", state.label.clone())
}

fn disclosure_control<State, Action, Seq, Toggle>(
    mut control: El<Seq, State, Action>,
    panel_id: Option<String>,
    expanded: bool,
    disabled: bool,
    on_toggle: Toggle,
) -> impl View<State, Action, GenetCtx, Element = GenetElement> + use<State, Action, Seq, Toggle>
where
    State: 'static,
    Action: 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
    Toggle: Fn(&mut State) + 'static,
{
    control = control.attr("data-disclosure-control", "true");
    if let Some(panel_id) = panel_id {
        control = control
            .attr("aria-controls", panel_id)
            .attr("aria-expanded", if expanded { "true" } else { "false" });
    }
    if disabled {
        control = control.attr("aria-disabled", "true");
    }
    focusable(on_click(control, move |state, event| {
        event.stop_propagation();
        if !disabled {
            on_toggle(state);
        }
    }))
}

#[cfg(test)]
#[path = "disclosure/tests.rs"]
mod tests;

#[path = "disclosure/state_ops.rs"]
mod state_ops;
