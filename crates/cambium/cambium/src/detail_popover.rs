use meristem::{AnyView, ViewSequence};

use crate::{
    GenetCtx, GenetElement, HoverContent, OverlayDismiss, OverlayRole, OverlaySurface, clickable,
    el, on_hover_content, overlay_surface, part, request_focus, with_ids,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DetailPopoverMode {
    #[default]
    Hidden,
    Peek,
    Pinned,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DetailPopoverState {
    pub mode: DetailPopoverMode,
    pub return_focus: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailPopoverEvent {
    Hover(bool),
    TogglePinned,
    Dismiss(OverlayDismiss),
}

impl DetailPopoverState {
    pub fn apply(&mut self, event: DetailPopoverEvent) {
        match event {
            DetailPopoverEvent::Hover(true) => {
                self.return_focus = false;
                if self.mode == DetailPopoverMode::Hidden {
                    self.mode = DetailPopoverMode::Peek;
                }
            },
            DetailPopoverEvent::Hover(false) => {
                if self.mode == DetailPopoverMode::Peek {
                    self.mode = DetailPopoverMode::Hidden;
                }
            },
            DetailPopoverEvent::TogglePinned => {
                if self.mode == DetailPopoverMode::Pinned {
                    self.mode = DetailPopoverMode::Hidden;
                    self.return_focus = true;
                } else {
                    self.mode = DetailPopoverMode::Pinned;
                    self.return_focus = false;
                }
            },
            DetailPopoverEvent::Dismiss(_) => {
                // The focus was never in what only showed.
                self.return_focus = self.mode == DetailPopoverMode::Pinned;
                self.mode = DetailPopoverMode::Hidden;
            },
        }
    }
}

pub fn detail_popover<State, Action, Trigger, Preview, Content, Change>(
    state: DetailPopoverState,
    surface: &OverlaySurface,
    trigger: Trigger,
    preview: Preview,
    content: Content,
    on_change: Change,
) -> Box<dyn AnyView<State, Action, GenetCtx, GenetElement>>
where
    State: 'static,
    Action: 'static,
    Trigger: ViewSequence<State, Action, GenetCtx, GenetElement>,
    Preview: ViewSequence<State, Action, GenetCtx, GenetElement>,
    Content: ViewSequence<State, Action, GenetCtx, GenetElement>,
    Change: Fn(&mut State, DetailPopoverEvent) + Clone + 'static,
{
    let change = on_change.clone();
    let pinned = state.mode == DetailPopoverMode::Pinned;
    let mut trigger = el::<_, State, Action>("div", trigger)
        .attr("class", "detail-popover-trigger")
        .attr("role", "button")
        .attr("aria-expanded", if pinned { "true" } else { "false" })
        .attr("aria-haspopup", "dialog");
    if let Some(relation) = match state.mode {
        DetailPopoverMode::Hidden => None,
        DetailPopoverMode::Peek => Some("aria-describedby"),
        DetailPopoverMode::Pinned => Some("aria-controls"),
    } {
        trigger = trigger.attr(relation, part("panel"));
    }
    let trigger = clickable(trigger, move |app_state: &mut State, _| {
        change(app_state, DetailPopoverEvent::TogglePinned);
    });
    let trigger = request_focus(trigger, state.return_focus);
    let change = on_change.clone();
    let surface = surface.clone().with_id(part("panel"));
    let panel = detail_popover_panel(state, &surface, preview, content, on_change);

    let root = el::<_, State, Action>("div", (trigger, panel)).attr("class", "detail-popover-root");
    Box::new(with_ids(
        on_hover_content(root, move |app_state: &mut State, preview: HoverContent| {
            change(app_state, DetailPopoverEvent::Hover(preview.shown));
        })
        .enabled(!pinned),
    ))
}

pub fn detail_popover_panel<State, Action, Preview, Content, Change>(
    state: DetailPopoverState,
    surface: &OverlaySurface,
    preview: Preview,
    content: Content,
    on_change: Change,
) -> Option<Box<dyn AnyView<State, Action, GenetCtx, GenetElement>>>
where
    State: 'static,
    Action: 'static,
    Preview: ViewSequence<State, Action, GenetCtx, GenetElement>,
    Content: ViewSequence<State, Action, GenetCtx, GenetElement>,
    Change: Fn(&mut State, DetailPopoverEvent) + Clone + 'static,
{
    match state.mode {
        DetailPopoverMode::Hidden => None,
        DetailPopoverMode::Peek => {
            let preview_surface = surface
                .clone()
                .with_role(OverlayRole::Tooltip)
                .dismiss_on_outside_click(false)
                .dismiss_on_escape(false);
            Some(Box::new(overlay_surface(
                &preview_surface,
                el::<_, State, Action>("div", preview).attr("class", "detail-popover-preview"),
                |_state: &mut State, _reason| {},
            )))
        },
        DetailPopoverMode::Pinned => {
            let pinned_surface = surface
                .clone()
                .with_role(OverlayRole::Dialog)
                .dismiss_on_outside_click(true)
                .dismiss_on_escape(true);
            Some(Box::new(overlay_surface(
                &pinned_surface,
                el::<_, State, Action>("div", content).attr("class", "detail-popover-content"),
                move |app_state: &mut State, reason| {
                    on_change(app_state, DetailPopoverEvent::Dismiss(reason));
                },
            )))
        },
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use genet_scripted_dom::{NodeId, ScriptedDom};
    use layout_dom_api::{LayoutDom, LocalName, Namespace};

    use super::*;
    use crate::{
        DomHandle, GenetAppRunner, Key, KeyEvent, NamedKey, Placement, PointerClick, button,
    };

    #[derive(Default)]
    struct State {
        popover: DetailPopoverState,
        used: usize,
    }

    fn surface() -> OverlaySurface {
        OverlaySurface::new(
            (90.0, 90.0, 20.0, 10.0),
            (60.0, 40.0),
            (0.0, 0.0, 160.0, 120.0),
        )
        .with_placement(Placement::Below)
        .with_label("Marker detail")
    }

    fn view(state: &State) -> Box<dyn AnyView<State, (), GenetCtx, GenetElement>> {
        detail_popover(
            state.popover,
            &surface(),
            "Marker",
            "Preview",
            button("Use detail", |state: &mut State, _| state.used += 1).attr("id", "detail-use"),
            |state: &mut State, event| state.popover.apply(event),
        )
    }

    fn attr<'a>(dom: &'a ScriptedDom, node: NodeId, name: &str) -> Option<&'a str> {
        dom.attribute(node, &Namespace::from(""), &LocalName::from(name))
    }

    fn find_attr(dom: &ScriptedDom, root: NodeId, name: &str, value: &str) -> Option<NodeId> {
        if attr(dom, root, name) == Some(value) {
            return Some(root);
        }
        dom.dom_children(root)
            .find_map(|child| find_attr(dom, child, name, value))
    }

    #[test]
    fn peek_pin_dismiss_and_restore_focus() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::<_, _, _, ()>::new(dom.clone(), view, State::default());
        let root = runner.root();
        let trigger =
            find_attr(&dom.borrow(), root, "class", "detail-popover-trigger").expect("trigger");

        runner.pointer_over(Some(trigger));
        for wake in runner.take_wakes() {
            runner.dispatch_wake(wake.id);
        }
        assert_eq!(runner.state().popover.mode, DetailPopoverMode::Peek);
        let preview = find_attr(&dom.borrow(), root, "role", "tooltip").expect("preview");
        assert_eq!(
            attr(&dom.borrow(), trigger, "aria-describedby"),
            attr(&dom.borrow(), preview, "id")
        );
        assert!(
            find_attr(
                &dom.borrow(),
                root,
                "class",
                "overlay-surface-dismiss-layer"
            )
            .is_none()
        );

        runner.pointer_over(Some(preview));
        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Escape)));
        assert_eq!(runner.state().popover.mode, DetailPopoverMode::Hidden);
        assert_eq!(runner.focus(), None);
        assert_eq!(attr(&dom.borrow(), trigger, "aria-describedby"), None);

        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Tab)));
        assert_eq!(runner.focus(), Some(trigger));
        assert_eq!(runner.state().popover.mode, DetailPopoverMode::Peek);

        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter)));
        assert_eq!(runner.state().popover.mode, DetailPopoverMode::Pinned);
        let panel = find_attr(&dom.borrow(), root, "role", "dialog").expect("detail");
        assert_eq!(
            attr(&dom.borrow(), trigger, "aria-controls"),
            attr(&dom.borrow(), panel, "id")
        );
        let inside = find_attr(&dom.borrow(), root, "id", "detail-use").expect("inside button");
        assert_eq!(runner.focus(), Some(inside));
        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Escape)));
        assert_eq!(runner.state().popover.mode, DetailPopoverMode::Hidden);
        assert_eq!(runner.focus(), Some(trigger));

        runner.dispatch_click(trigger, PointerClick::at((1.0, 1.0)));
        let outside = find_attr(
            &dom.borrow(),
            root,
            "class",
            "overlay-surface-dismiss-layer",
        )
        .expect("outside layer");
        runner.dispatch_click(outside, PointerClick::at((1.0, 1.0)));
        assert_eq!(runner.state().popover.mode, DetailPopoverMode::Hidden);
        assert_eq!(runner.focus(), Some(trigger));
    }
}
