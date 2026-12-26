use core::marker::PhantomData;
use std::cell::Cell;
use std::rc::Rc;

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};
use meristem::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};

use crate::pod::GenetElement;
use crate::{ElementView, GenetCtx, OptionalAction, Propagation};

const ON_POINTER_ID: ViewId = ViewId::new(0x504F_494E);

/// Marks an area that something inside it moves in, as a split is for the divider between its
/// panes. What the pointer does to that thing is then also told in the coordinates of the area.
pub const POINTER_AREA_ATTRIBUTE: &str = "data-cambium-pointer-area";

/// Where the pointer is in the area around the element that hears of it, and how large that is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerArea {
    pub local: (f32, f32),
    pub size: (f32, f32),
}

/// The nearest element around this one that is marked as an area.
pub fn pointer_area(dom: &ScriptedDom, node: NodeId) -> Option<NodeId> {
    let marked = LocalName::from(POINTER_AREA_ATTRIBUTE);
    let mut around = std::iter::successors(dom.parent(node), |node| dom.parent(*node));
    around.find(|node| {
        dom.attribute(*node, &Namespace::from(""), &marked)
            .is_some()
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointerButton {
    #[default]
    Primary,
    Secondary,
    Auxiliary,
}

#[derive(Clone, Debug)]
pub struct PointerEvent {
    pub phase: PointerPhase,
    pub button: PointerButton,
    pub pointer_id: i32,
    pub modifiers: crate::Modifiers,
    pub local: (f32, f32),
    pub size: (f32, f32),
    /// The marked area around the element, or the window if there is none. Unlike `local` it stays
    /// put while the element moves. A host that does not know it leaves it out.
    pub area: Option<PointerArea>,
    /// Whether the press came down on a control inside the element, which hears of it by itself.
    pub on_control: bool,
    pub prop: Propagation,
    rebuild_deferred: Rc<Cell<bool>>,
    capture_requested: Rc<Cell<bool>>,
}

impl PointerEvent {
    pub fn new(phase: PointerPhase, local: (f32, f32), size: (f32, f32)) -> Self {
        Self {
            phase,
            button: PointerButton::Primary,
            pointer_id: 0,
            modifiers: crate::Modifiers::default(),
            local,
            size,
            area: None,
            on_control: false,
            prop: Propagation::new(),
            rebuild_deferred: Rc::new(Cell::new(false)),
            capture_requested: Rc::new(Cell::new(false)),
        }
    }

    pub fn with_button(mut self, button: PointerButton) -> Self {
        self.button = button;
        self
    }

    pub fn with_area(mut self, area: Option<PointerArea>) -> Self {
        self.area = area;
        self
    }

    /// How far across the element the pointer is, from the side where its lines begin.
    pub fn from_start(&self) -> f32 {
        self.prop.from_start(self.local.0, self.size.0)
    }

    pub fn capture_pointer(&self) {
        if self.phase == PointerPhase::Down {
            self.capture_requested.set(true);
        }
    }

    pub(crate) fn capture_requested(&self) -> bool {
        self.capture_requested.get()
    }

    pub fn with_modifiers(mut self, modifiers: crate::Modifiers) -> Self {
        self.modifiers = modifiers;
        self
    }
    pub fn with_pointer_id(mut self, pointer_id: i32) -> Self {
        self.pointer_id = pointer_id;
        self
    }

    pub fn defer_rebuild(&self) {
        self.rebuild_deferred.set(true);
    }

    pub(crate) fn rebuild_is_deferred(&self) -> bool {
        self.rebuild_deferred.get()
    }
}

pub struct OnPointer<V, State, Action, F> {
    child: V,
    handler: F,
    phantom: PhantomData<fn() -> (State, Action)>,
}

pub fn on_pointer<V, State, Action, OA, F>(child: V, handler: F) -> OnPointer<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, PointerEvent) -> OA + 'static,
{
    OnPointer {
        child,
        handler,
        phantom: PhantomData,
    }
}

pub struct OnPointerState<S> {
    child_state: S,
    node: NodeId,
    path: Vec<ViewId>,
}

impl<V, State, Action, F> ViewMarker for OnPointer<V, State, Action, F> {}

impl<V, State, Action, OA, F> View<State, Action, GenetCtx> for OnPointer<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, PointerEvent) -> OA + 'static,
{
    type ViewState = OnPointerState<V::ViewState>;
    type Element = GenetElement;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        ctx.with_id(ON_POINTER_ID, |ctx| {
            let (element, child_state) = self.child.build(ctx, app_state);
            let node = element.node;
            let path = ctx.view_path().to_vec();
            ctx.register_pointer(node, path.clone());
            (
                element,
                OnPointerState {
                    child_state,
                    node,
                    path,
                },
            )
        })
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        ctx.with_id(ON_POINTER_ID, |ctx| {
            let prev_node = view_state.node;
            self.child.rebuild(
                &prev.child,
                &mut view_state.child_state,
                ctx,
                element.reborrow_mut(),
                app_state,
            );
            let node = *element.node;
            if node != prev_node || ctx.view_path() != view_state.path.as_slice() {
                ctx.unregister_pointer(prev_node);
                let path = ctx.view_path().to_vec();
                ctx.register_pointer(node, path.clone());
                view_state.node = node;
                view_state.path = path;
            }
        });
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
    ) {
        ctx.with_id(ON_POINTER_ID, |ctx| {
            ctx.unregister_pointer(view_state.node);
            self.child
                .teardown(&mut view_state.child_state, ctx, element);
        });
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        let Some(first) = message.take_first() else {
            return MessageResult::Stale;
        };
        if first != ON_POINTER_ID {
            return MessageResult::Stale;
        }
        if message.remaining_path().is_empty() {
            match message.take_message::<PointerEvent>() {
                Some(event) => match (self.handler)(app_state, *event).action() {
                    Some(a) => MessageResult::Action(a),
                    None => MessageResult::Nop,
                },
                None => MessageResult::Stale,
            }
        } else {
            self.child
                .message(&mut view_state.child_state, message, element, app_state)
        }
    }
}

impl<V, State, Action, OA, F> ElementView<State, Action> for OnPointer<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, PointerEvent) -> OA + 'static,
{
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::custom_leaf;
    use crate::{AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, el};
    use genet_scripted_dom::ScriptedDom;
    use layout_dom_api::{LayoutDom, LocalName, Namespace};
    use sprigging::{Knob, Size};
    use std::cell::RefCell;
    use std::rc::Rc;

    const KNOB_KEY: u64 = 3;
    const BOX: (f32, f32) = (48.0, 48.0);

    struct KnobState {
        knob: Knob,
    }

    type KnobView = Box<dyn AnyView<KnobState, (), GenetCtx, GenetElement>>;

    fn knob_view(_s: &KnobState) -> KnobView {
        Box::new(on_pointer(
            custom_leaf::<KnobState, ()>(KNOB_KEY, 48, 48),
            |s: &mut KnobState, e: PointerEvent| {
                if matches!(e.phase, PointerPhase::Down | PointerPhase::Move) {
                    s.knob.set_value((e.local.0 / e.size.0).clamp(0.0, 1.0));
                }
            },
        ))
    }

    fn drag(phase: PointerPhase, x: f32) -> PointerEvent {
        PointerEvent::new(phase, (x, 24.0), BOX)
    }

    #[test]
    fn dragging_a_pointer_wrapped_leaf_drives_the_knob_from_the_view_layer() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::<_, _, _, ()>::new(
            dom.clone(),
            knob_view,
            KnobState {
                knob: Knob::new(Size {
                    width: 48.0,
                    height: 48.0,
                }),
            },
        );
        let root = runner.root();

        assert_eq!(
            dom.borrow()
                .element_name(root)
                .map(|q| q.local.to_string())
                .as_deref(),
            Some("custom-leaf"),
            "on_pointer wraps the leaf element itself; nothing wraps it in a div",
        );
        assert_eq!(runner.state().knob.value(), 0.0, "knob starts at zero");

        runner.dispatch_pointer_down(root, drag(PointerPhase::Down, 24.0));
        assert_eq!(runner.state().knob.value(), 0.5, "press sets the value");
        assert_eq!(
            runner.pointer_capture(),
            Some(root),
            "the leaf captures the drag, so moves route to it even outside its box",
        );

        runner.dispatch_pointer_move(drag(PointerPhase::Move, 36.0));
        assert_eq!(
            runner.state().knob.value(),
            0.75,
            "the drag tracks the pointer"
        );

        runner.dispatch_pointer_move(drag(PointerPhase::Move, 96.0));
        assert_eq!(
            runner.state().knob.value(),
            1.0,
            "past the edge clamps to full"
        );

        runner.dispatch_pointer_up(drag(PointerPhase::Up, 0.0));
        assert_eq!(
            runner.state().knob.value(),
            1.0,
            "release does not reset the value"
        );
        assert_eq!(runner.pointer_capture(), None, "up releases the capture");
    }

    struct ButtonState {
        seen: Vec<(PointerPhase, PointerButton)>,
    }

    type ButtonView = Box<dyn AnyView<ButtonState, (), GenetCtx, GenetElement>>;

    fn button_view(_state: &ButtonState) -> ButtonView {
        Box::new(on_pointer(
            el("div", ()),
            |state: &mut ButtonState, event: PointerEvent| {
                state.seen.push((event.phase, event.button));
            },
        ))
    }

    #[test]
    fn a_secondary_press_routes_to_the_handler_without_capturing() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::<_, _, _, ()>::new(
            dom.clone(),
            button_view,
            ButtonState { seen: Vec::new() },
        );
        let root = runner.root();

        runner.dispatch_pointer_down(
            root,
            PointerEvent::new(PointerPhase::Down, (6.0, 7.0), BOX)
                .with_button(PointerButton::Secondary),
        );
        assert_eq!(
            runner.state().seen,
            vec![(PointerPhase::Down, PointerButton::Secondary)],
            "the handler receives the press and is told it was the right button",
        );
        assert_eq!(
            runner.pointer_capture(),
            None,
            "a secondary press is one-shot: it begins no drag",
        );

        runner.dispatch_pointer_move(drag(PointerPhase::Move, 20.0));
        runner.dispatch_pointer_up(drag(PointerPhase::Up, 20.0));
        assert_eq!(
            runner.state().seen.len(),
            1,
            "no capture means no Move and no stray Up",
        );

        runner.dispatch_pointer_down(root, drag(PointerPhase::Down, 12.0));
        assert_eq!(
            runner.state().seen.last().copied(),
            Some((PointerPhase::Down, PointerButton::Primary)),
            "`PointerEvent::new` is unchanged: it means the primary button",
        );
        assert_eq!(runner.pointer_capture(), Some(root));
    }

    #[test]
    fn a_secondary_press_leaves_an_active_capture_alone() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::<_, _, _, ()>::new(
            dom.clone(),
            button_view,
            ButtonState { seen: Vec::new() },
        );
        let root = runner.root();

        runner.dispatch_pointer_down(root, drag(PointerPhase::Down, 12.0));
        assert_eq!(runner.pointer_capture(), Some(root));

        runner.dispatch_pointer_down(
            root,
            PointerEvent::new(PointerPhase::Down, (6.0, 7.0), BOX)
                .with_button(PointerButton::Secondary),
        );
        assert_eq!(
            runner.pointer_capture(),
            Some(root),
            "the left button still owns the gesture",
        );

        runner.dispatch_pointer_up(drag(PointerPhase::Up, 20.0));
        assert_eq!(runner.pointer_capture(), None, "the left release ends it");
    }

    struct DeferredState {
        value: u8,
    }

    type DeferredView = Box<dyn AnyView<DeferredState, (), GenetCtx, GenetElement>>;

    fn deferred_view(state: &DeferredState) -> DeferredView {
        Box::new(on_pointer(
            el("div", ()).attr("data-value", state.value.to_string()),
            |state: &mut DeferredState, event: PointerEvent| {
                state.value = match event.phase {
                    PointerPhase::Down => 1,
                    PointerPhase::Move => 2,
                    PointerPhase::Up => 3,
                    PointerPhase::Cancel => 0,
                };
                if matches!(event.phase, PointerPhase::Move) {
                    event.defer_rebuild();
                }
            },
        ))
    }

    fn rendered_value(dom: &ScriptedDom, root: genet_scripted_dom::NodeId) -> String {
        dom.attribute(root, &Namespace::from(""), &LocalName::from("data-value"))
            .unwrap_or_default()
            .to_string()
    }

    #[test]
    fn deferred_move_updates_state_then_settles_the_dom_on_release() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::<_, _, _, ()>::new(
            dom.clone(),
            deferred_view,
            DeferredState { value: 0 },
        );
        let root = runner.root();

        runner.dispatch_pointer_down(root, drag(PointerPhase::Down, 4.0));
        assert_eq!(runner.state().value, 1);
        assert_eq!(rendered_value(&dom.borrow(), root), "1");

        runner.dispatch_pointer_move(drag(PointerPhase::Move, 12.0));
        assert_eq!(
            runner.state().value,
            2,
            "the custom leaf can read live state"
        );
        assert_eq!(
            rendered_value(&dom.borrow(), root),
            "1",
            "captured move leaves retained target geometry untouched",
        );

        runner.dispatch_pointer_up(drag(PointerPhase::Up, 20.0));
        assert_eq!(runner.state().value, 3);
        assert_eq!(
            rendered_value(&dom.borrow(), root),
            "3",
            "release reconciles the retained view",
        );
        assert_eq!(runner.pointer_capture(), None);
    }
}
