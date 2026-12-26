use meristem::AnyView;

use crate::{
    BESIDE_MODAL_ATTRIBUTE, FocusScope, GenetCtx, GenetElement, OverlayDismiss, PointerClick,
    Tooltip, el, focus_scope, on_click, on_dismiss, part, pop_up, request_focus, tooltip, with_ids,
};

pub type PopoverView<State, Action> = Box<dyn AnyView<State, Action, GenetCtx, GenetElement>>;

pub const POPOVER_CSS: &str = "\
    .popover-anchor { position: relative; display: flex; } \
    .popover-dismiss { position: fixed; left: 0px; top: 0px; right: 0px; bottom: 0px; z-index: 50; } \
    .popover { position: absolute; z-index: 51; } \
    .popover[data-placement=below-start] { inset-inline-start: 0px; top: 100%; } \
    .popover[data-placement=below-end] { inset-inline-end: 0px; top: 100%; } \
    .popover[data-placement=above-start] { inset-inline-start: 0px; bottom: 100%; } \
    .popover[data-placement=above-end] { inset-inline-end: 0px; bottom: 100%; }";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopoverPlacement {
    #[default]
    BelowStart,
    BelowEnd,
    AboveStart,
    AboveEnd,
}

impl PopoverPlacement {
    pub fn token(self) -> &'static str {
        match self {
            Self::BelowStart => "below-start",
            Self::BelowEnd => "below-end",
            Self::AboveStart => "above-start",
            Self::AboveEnd => "above-end",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PopoverState {
    pub open: bool,
    pub return_focus: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopoverEvent {
    Toggle,
    Dismiss(OverlayDismiss),
}

impl PopoverState {
    pub fn apply(&mut self, event: PopoverEvent) {
        match event {
            PopoverEvent::Toggle => {
                self.return_focus = self.open;
                self.open = !self.open;
            },
            PopoverEvent::Dismiss(_) => self.close(),
        }
    }

    pub fn close(&mut self) {
        self.return_focus = self.open;
        self.open = false;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Popover<'a> {
    pub label: &'a str,
    pub placement: PopoverPlacement,
    pub open: bool,
    pub return_focus: bool,
    /// Shows an icon's name in a [`Tooltip`](crate::Tooltip), instead of a title bar's hint.
    pub tooltip: bool,
    pub trigger_attrs: Vec<(&'static str, String)>,
}

impl<'a> Popover<'a> {
    pub fn new(label: &'a str, state: &PopoverState) -> Self {
        Self {
            label,
            placement: PopoverPlacement::default(),
            open: state.open,
            return_focus: state.return_focus,
            tooltip: false,
            trigger_attrs: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = placement;
        self
    }

    #[must_use]
    pub fn with_tooltip(mut self) -> Self {
        self.tooltip = true;
        self
    }

    #[must_use]
    pub fn with_trigger_attr(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.trigger_attrs.push((name, value.into()));
        self
    }
}

pub fn popover<State, Action, Change, Body>(
    popover: Popover<'_>,
    on_change: Change,
    body: Body,
) -> PopoverView<State, Action>
where
    State: 'static,
    Action: 'static,
    Change: Fn(&mut State, PopoverEvent) + Clone + 'static,
    Body: FnOnce() -> Option<PopoverView<State, Action>>,
{
    popover_with_icon(popover, None, on_change, body)
}

pub fn popover_with_icon<State, Action, Change, Body>(
    popover: Popover<'_>,
    mark: Option<&'static str>,
    on_change: Change,
    body: Body,
) -> PopoverView<State, Action>
where
    State: 'static,
    Action: 'static,
    Change: Fn(&mut State, PopoverEvent) + Clone + 'static,
    Body: FnOnce() -> Option<PopoverView<State, Action>>,
{
    let body = if popover.open { body() } else { None };
    let open = body.is_some();

    let toggle = on_change.clone();
    let has_hint = mark.is_some() && !popover.tooltip;
    let hint = has_hint.then(|| {
        el("span", popover.label.to_owned())
            .attr("class", "title-command-hint")
            .attr("aria-hidden", "true")
    });
    let mut trigger = crate::button_with(
        (mark.unwrap_or(popover.label).to_owned(), hint),
        move |app: &mut State, _: PointerClick| toggle(app, PopoverEvent::Toggle),
    )
    .attr("aria-haspopup", "dialog")
    .attr("aria-expanded", if open { "true" } else { "false" });
    if mark.is_some() {
        trigger = trigger.attr("data-icon-button", "true");
    }
    if has_hint {
        trigger = trigger
            .attr(crate::TIP_ATTRIBUTE, "")
            .attr("aria-label", popover.label.to_owned())
            .attr("title", popover.label.to_owned());
    }
    if open {
        trigger = trigger.attr("aria-controls", part("popover"));
    }
    for (name, value) in popover.trigger_attrs {
        trigger = trigger.attr(name, value);
    }
    let trigger = request_focus(trigger, popover.return_focus);
    let trigger: PopoverView<State, Action> = if mark.is_some() && popover.tooltip {
        Box::new(tooltip(Tooltip::new(popover.label).naming(), trigger))
    } else {
        Box::new(trigger)
    };

    let panel = body.map(|body| {
        let outside = on_change.clone();
        let panel = el::<_, State, Action>("div", body)
            .attr("class", "popover")
            .attr("role", "dialog")
            .attr("aria-modal", "true")
            .attr("id", part("popover"))
            .attr("aria-label", popover.label.to_string())
            .attr("data-placement", popover.placement.token());
        (
            on_click(
                el::<_, State, Action>("div", ())
                    .attr("class", "popover-dismiss")
                    .attr("aria-hidden", "true"),
                move |app: &mut State, _: PointerClick| {
                    outside(app, PopoverEvent::Dismiss(OverlayDismiss::OutsideClick));
                },
            ),
            pop_up(on_dismiss(
                focus_scope(panel, FocusScope::modal()),
                move |app: &mut State, reason| on_change(app, PopoverEvent::Dismiss(reason)),
            )),
        )
    });
    // What says that it is open can also be asked to close.
    let anchor = el::<_, State, Action>("div", (trigger, panel))
        .attr("class", "popover-anchor")
        .attr(BESIDE_MODAL_ATTRIBUTE, "group");
    Box::new(with_ids(anchor))
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use genet_scripted_dom::{NodeId, ScriptedDom};
    use layout_dom_api::{LayoutDom, LocalName, Namespace};

    use super::*;
    use crate::test_page::Page;
    use crate::{DomHandle, GenetAppRunner, Key, KeyEvent, NamedKey, button};

    #[derive(Default)]
    struct State {
        popover: PopoverState,
        confirmed: usize,
    }

    fn view(state: &State) -> PopoverView<State, ()> {
        popover(
            Popover::new("Open", &state.popover)
                .with_placement(PopoverPlacement::BelowStart)
                .with_trigger_attr("id", "open"),
            |app: &mut State, event| app.popover.apply(event),
            || {
                Some(Box::new(
                    button("Confirm", |app: &mut State, _| {
                        app.confirmed += 1;
                        app.popover.close();
                    })
                    .attr("id", "confirm"),
                ) as PopoverView<State, ()>)
            },
        )
    }

    type TestRunner =
        GenetAppRunner<State, fn(&State) -> PopoverView<State, ()>, PopoverView<State, ()>, ()>;

    fn attr<'a>(dom: &'a ScriptedDom, node: NodeId, name: &str) -> Option<&'a str> {
        dom.attribute(node, &Namespace::from(""), &LocalName::from(name))
    }

    fn find(dom: &ScriptedDom, root: NodeId, name: &str, value: &str) -> Option<NodeId> {
        if attr(dom, root, name) == Some(value) {
            return Some(root);
        }
        dom.dom_children(root)
            .find_map(|child| find(dom, child, name, value))
    }

    fn runner() -> (DomHandle, TestRunner) {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let runner = GenetAppRunner::new(
            dom.clone(),
            view as fn(&State) -> PopoverView<State, ()>,
            State::default(),
        );
        (dom, runner)
    }

    #[test]
    fn a_closed_popover_is_a_trigger_that_announces_its_dialog() {
        let (dom, runner) = runner();
        let dom = dom.borrow();
        let root = runner.root();
        let trigger = find(&dom, root, "id", "open").expect("trigger");
        assert_eq!(attr(&dom, trigger, "aria-haspopup"), Some("dialog"));
        assert_eq!(attr(&dom, trigger, "aria-expanded"), Some("false"));
        assert!(find(&dom, root, "role", "dialog").is_none());
    }

    fn icons(_: &State) -> PopoverView<State, ()> {
        let closed = PopoverState::default();
        let icon = |tooltip| {
            let mut popover = Popover::new("Choose", &closed);
            popover.tooltip = tooltip;
            popover_with_icon(popover, Some("v"), |_: &mut State, _| (), || None)
        };
        Box::new(el("div", vec![icon(false), icon(true)]))
    }

    #[test]
    fn an_icon_has_its_name_in_a_title_bars_hint_or_in_a_tooltip() {
        let page = Page::new(State::default(), icons);
        let told = page.all("button").into_iter().map(|button| {
            let title = page.attr(button, "title");
            (page.name(button), page.text(button), title.is_some())
        });
        assert_eq!(
            told.collect::<Vec<_>>(),
            [
                ("Choose".to_owned(), "vChoose".to_owned(), true),
                ("Choose".to_owned(), "v".to_owned(), false),
            ]
        );
    }

    #[test]
    fn the_trigger_opens_the_panel_where_its_placement_says() {
        let (dom, mut runner) = runner();
        let root = runner.root();
        let trigger = find(&dom.borrow(), root, "id", "open").expect("trigger");
        runner.dispatch_click(trigger, PointerClick::at((1.0, 1.0)));
        assert!(runner.state().popover.open);
        let dom_ref = dom.borrow();
        let panel = find(&dom_ref, root, "role", "dialog").expect("panel");
        assert_eq!(attr(&dom_ref, panel, "aria-label"), Some("Open"));
        assert_eq!(attr(&dom_ref, panel, "data-placement"), Some("below-start"));
        let trigger = find(&dom_ref, root, "id", "open").expect("trigger");
        assert_eq!(attr(&dom_ref, trigger, "aria-expanded"), Some("true"));
    }

    #[test]
    fn escape_an_outside_click_and_the_action_close_it_and_return_focus() {
        let (dom, mut runner) = runner();
        let root = runner.root();
        let trigger = find(&dom.borrow(), root, "id", "open").expect("trigger");

        runner.dispatch_click(trigger, PointerClick::at((1.0, 1.0)));
        let confirm = find(&dom.borrow(), root, "id", "confirm").expect("inside");
        runner.set_focus(Some(confirm));
        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Escape)));
        assert!(!runner.state().popover.open);
        let trigger = find(&dom.borrow(), root, "id", "open").expect("trigger");
        assert_eq!(runner.focus(), Some(trigger));

        runner.dispatch_click(trigger, PointerClick::at((1.0, 1.0)));
        let outside = find(&dom.borrow(), root, "class", "popover-dismiss").expect("layer");
        runner.dispatch_click(outside, PointerClick::at((1.0, 1.0)));
        assert!(!runner.state().popover.open);
        let trigger = find(&dom.borrow(), root, "id", "open").expect("trigger");
        assert_eq!(runner.focus(), Some(trigger));

        runner.dispatch_click(trigger, PointerClick::at((1.0, 1.0)));
        let confirm = find(&dom.borrow(), root, "id", "confirm").expect("inside");
        runner.dispatch_click(confirm, PointerClick::at((1.0, 1.0)));
        assert_eq!(runner.state().confirmed, 1);
        assert!(!runner.state().popover.open);
        let trigger = find(&dom.borrow(), root, "id", "open").expect("trigger");
        assert_eq!(runner.focus(), Some(trigger));
    }

    #[test]
    fn an_open_popover_leaves_only_itself_and_its_trigger_in_use() {
        let (dom, mut runner) = runner();
        let root = runner.root();
        let at = |id| find(&dom.borrow(), root, "id", id).expect(id);
        runner.dispatch_click(at("open"), PointerClick::at((1.0, 1.0)));
        let panel = find(&dom.borrow(), root, "role", "dialog").expect("panel");
        assert_eq!(
            attr(&dom.borrow(), at("open"), "aria-controls"),
            attr(&dom.borrow(), panel, "id")
        );
        assert_eq!(runner.modal_scope(), Some(panel));
        assert_eq!(runner.focus(), Some(at("confirm")));
        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Tab)));
        assert_eq!(runner.focus(), Some(at("confirm")));
        assert_eq!(
            runner.unavailable(at("open")),
            None,
            "it closes what it opened"
        );

        runner.dispatch_click(at("open"), PointerClick::at((1.0, 1.0)));
        assert!(!runner.state().popover.open);
        assert_eq!(runner.modal_scope(), None);
        assert_eq!(attr(&dom.borrow(), at("open"), "aria-controls"), None);
    }

    #[test]
    fn the_trigger_toggles_and_only_a_close_returns_focus() {
        let mut state = PopoverState::default();
        state.apply(PopoverEvent::Toggle);
        assert_eq!(
            state,
            PopoverState {
                open: true,
                return_focus: false
            }
        );
        state.apply(PopoverEvent::Toggle);
        assert_eq!(
            state,
            PopoverState {
                open: false,
                return_focus: true
            }
        );
        state.close();
        assert!(
            !state.return_focus,
            "closing a closed popover returns nothing"
        );
    }
}
