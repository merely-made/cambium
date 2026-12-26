use cambium::{
    DispatchOutcome, DomHandle, FileEvent, FileRequest, GenetAppRunner, HoverDelays, HoverEvent,
    KeyEvent, OpenOver, Operation, OperationKind, PointerClick, PointerEvent, Shift, TextCommand,
    Unavailable, ValueEvent, Wake, WheelEvent,
};
use genet_scripted_dom::NodeId;
use layout_dom_api::{DomMutation, LayoutDom as _, LayoutDomMut as _};

use crate::meristem_bounds::RootView;

pub(crate) mod sealed {
    pub trait Sealed {}
}

pub trait HostTree<State>: sealed::Sealed {
    fn dom(&self) -> DomHandle;
    fn root(&self) -> NodeId;
    fn mount(&self) -> NodeId;
    fn drain_mutations(&mut self, out: &mut Vec<DomMutation<NodeId>>);
    fn state(&self) -> &State;
    fn update(&mut self, f: impl FnOnce(&mut State));
    fn focus(&self) -> Option<NodeId>;
    fn set_focus(&mut self, node: Option<NodeId>);
    /// Whether what has the focus shows it.
    fn focus_shows(&self) -> bool;
    /// Lets what has the focus show it, and what gets it next, until something is pressed.
    fn show_focus(&mut self);
    /// What has the focus, if it should now be scrolled into view.
    fn take_focus_to_show(&mut self) -> Option<NodeId>;
    fn focusables(&self) -> Vec<NodeId>;
    /// What Tab stops at, one after another.
    fn tab_stops(&self) -> Vec<NodeId>;
    fn default_prevented(&self) -> bool;
    fn outcome(&self) -> DispatchOutcome;
    /// Whether anything hears a click that is asked for here.
    fn takes_click(&self, node: NodeId) -> bool;
    /// Whether anything hears keys here, and so may take an edit.
    fn takes_edit(&self, node: NodeId) -> bool;
    fn takes_value(&self, node: NodeId) -> bool;
    fn takes_operation(&self, node: NodeId, kind: OperationKind) -> bool;
    fn operation_target(&self, hit: NodeId, kind: OperationKind) -> Option<NodeId>;
    fn focus_target(&self, hit: NodeId) -> Option<NodeId>;
    /// Why an element cannot be used now, if it cannot.
    fn unavailable(&self, node: NodeId) -> Option<Unavailable>;
    /// The open dialog that everything around it has to wait for.
    fn modal_scope(&self) -> Option<NodeId>;
    /// What is open over the rest, the last on top. It stays in view.
    fn open_layers(&self) -> Vec<OpenOver>;
    /// Moves an open layer from where its styles put it. `margins` are the ones that it has on the
    /// left, right, top and bottom while it has not been moved.
    fn move_layer(&mut self, node: NodeId, shift: Shift, margins: [f32; 4]);
    fn pointer_capture(&self) -> Option<NodeId>;
    fn pointer_capture_owner(&self) -> Option<(i32, cambium::PointerButton)>;
    fn pointer_target(&self, hit: NodeId) -> Option<NodeId>;
    fn wheel_target(&self, hit: NodeId) -> Option<NodeId>;
    fn hover_target(&self, hit: NodeId) -> Option<NodeId>;
    fn take_file_request(&mut self) -> Option<FileRequest>;
    fn dispatch_click(&mut self, target: NodeId, event: PointerClick);
    /// A press, which moves the focus. Its click comes with the release.
    fn dispatch_press(&mut self, target: NodeId);
    fn dispatch_click_after_press(&mut self, target: NodeId, event: PointerClick);
    /// The first that would hear a click here.
    fn click_target(&self, hit: NodeId) -> Option<NodeId>;
    fn dispatch_activation(&mut self, target: NodeId, event: PointerClick);
    fn dispatch_value(&mut self, target: NodeId, event: ValueEvent);
    fn dispatch_operation<E: Operation>(&mut self, target: NodeId, event: E);
    fn dispatch_edit(&mut self, target: NodeId, edit: TextCommand);
    fn dispatch_file(&mut self, target: NodeId, event: FileEvent);
    fn dispatch_key(&mut self, event: KeyEvent);
    fn dispatch_pointer_down(&mut self, target: NodeId, event: PointerEvent);
    fn dispatch_pointer_move(&mut self, event: PointerEvent);
    fn dispatch_pointer_up(&mut self, event: PointerEvent);
    fn dispatch_pointer_cancel(&mut self, mut event: PointerEvent) {
        event.phase = cambium::PointerPhase::Cancel;
        self.dispatch_pointer_up(event);
    }
    fn dispatch_hover(&mut self, target: NodeId, event: HoverEvent);
    fn dispatch_wheel(&mut self, target: NodeId, event: WheelEvent);
    /// A press that the host answers itself. The focus goes there if it can.
    fn note_press(&mut self, target: NodeId);
    /// What the pointer is over now.
    fn pointer_over(&mut self, hit: Option<NodeId>);
    fn set_hover_delays(&mut self, delays: HoverDelays);
    /// What the host has to come back for.
    fn take_wakes(&mut self) -> Vec<Wake>;
    fn dispatch_wake(&mut self, id: u64);
}

impl<State, Logic, V> sealed::Sealed for GenetAppRunner<State, Logic, V, ()>
where
    State: 'static,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
}

impl<State, Logic, V> HostTree<State> for GenetAppRunner<State, Logic, V, ()>
where
    State: 'static,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    fn dom(&self) -> DomHandle {
        GenetAppRunner::dom(self)
    }

    fn root(&self) -> NodeId {
        GenetAppRunner::root(self)
    }

    fn mount(&self) -> NodeId {
        GenetAppRunner::dom(self).borrow().document()
    }

    fn drain_mutations(&mut self, out: &mut Vec<DomMutation<NodeId>>) {
        GenetAppRunner::dom(self).borrow_mut().drain_mutations(out);
    }

    fn state(&self) -> &State {
        GenetAppRunner::state(self)
    }

    fn update(&mut self, f: impl FnOnce(&mut State)) {
        GenetAppRunner::update(self, f);
    }

    fn focus(&self) -> Option<NodeId> {
        GenetAppRunner::focus(self)
    }

    fn set_focus(&mut self, node: Option<NodeId>) {
        GenetAppRunner::set_focus(self, node);
    }

    fn focus_shows(&self) -> bool {
        GenetAppRunner::focus_shows(self)
    }

    fn show_focus(&mut self) {
        GenetAppRunner::show_focus(self);
    }

    fn focusables(&self) -> Vec<NodeId> {
        GenetAppRunner::focusables(self)
    }

    fn tab_stops(&self) -> Vec<NodeId> {
        GenetAppRunner::tab_stops(self)
    }

    fn default_prevented(&self) -> bool {
        GenetAppRunner::default_prevented(self)
    }

    fn outcome(&self) -> DispatchOutcome {
        GenetAppRunner::outcome(self)
    }

    fn takes_click(&self, node: NodeId) -> bool {
        GenetAppRunner::takes_click(self, node)
    }

    fn takes_edit(&self, node: NodeId) -> bool {
        GenetAppRunner::takes_edit(self, node)
    }

    fn takes_value(&self, node: NodeId) -> bool {
        GenetAppRunner::takes_value(self, node)
    }

    fn takes_operation(&self, node: NodeId, kind: OperationKind) -> bool {
        GenetAppRunner::takes_operation(self, node, kind)
    }

    fn operation_target(&self, hit: NodeId, kind: OperationKind) -> Option<NodeId> {
        GenetAppRunner::operation_target(self, hit, kind)
    }

    fn focus_target(&self, hit: NodeId) -> Option<NodeId> {
        GenetAppRunner::focus_target(self, hit)
    }

    fn unavailable(&self, node: NodeId) -> Option<Unavailable> {
        GenetAppRunner::unavailable(self, node)
    }

    fn modal_scope(&self) -> Option<NodeId> {
        GenetAppRunner::modal_scope(self)
    }

    fn open_layers(&self) -> Vec<OpenOver> {
        GenetAppRunner::open_layers(self)
    }

    fn move_layer(&mut self, node: NodeId, shift: Shift, margins: [f32; 4]) {
        GenetAppRunner::move_layer(self, node, shift, margins);
    }

    fn dispatch_activation(&mut self, target: NodeId, event: PointerClick) {
        GenetAppRunner::dispatch_activation(self, target, event);
    }

    fn dispatch_operation<E: Operation>(&mut self, target: NodeId, event: E) {
        GenetAppRunner::dispatch_operation(self, target, event);
    }

    fn dispatch_edit(&mut self, target: NodeId, edit: TextCommand) {
        GenetAppRunner::dispatch_edit(self, target, edit);
    }

    fn pointer_capture_owner(&self) -> Option<(i32, cambium::PointerButton)> {
        GenetAppRunner::pointer_capture_owner(self)
    }

    fn pointer_capture(&self) -> Option<NodeId> {
        GenetAppRunner::pointer_capture(self)
    }

    fn pointer_target(&self, hit: NodeId) -> Option<NodeId> {
        GenetAppRunner::pointer_target(self, hit)
    }

    fn wheel_target(&self, hit: NodeId) -> Option<NodeId> {
        GenetAppRunner::wheel_target(self, hit)
    }

    fn take_file_request(&mut self) -> Option<FileRequest> {
        GenetAppRunner::take_file_request(self)
    }

    fn dispatch_click(&mut self, target: NodeId, event: PointerClick) {
        GenetAppRunner::dispatch_click(self, target, event);
    }

    fn dispatch_press(&mut self, target: NodeId) {
        GenetAppRunner::dispatch_press(self, target);
    }

    fn dispatch_click_after_press(&mut self, target: NodeId, event: PointerClick) {
        GenetAppRunner::dispatch_click_after_press(self, target, event);
    }

    fn click_target(&self, hit: NodeId) -> Option<NodeId> {
        GenetAppRunner::click_target(self, hit)
    }

    fn dispatch_value(&mut self, target: NodeId, event: ValueEvent) {
        GenetAppRunner::dispatch_value(self, target, event);
    }

    fn dispatch_file(&mut self, target: NodeId, event: FileEvent) {
        GenetAppRunner::dispatch_file(self, target, event);
    }

    fn dispatch_key(&mut self, event: KeyEvent) {
        GenetAppRunner::dispatch_key(self, event);
    }

    fn dispatch_pointer_down(&mut self, target: NodeId, event: PointerEvent) {
        GenetAppRunner::dispatch_pointer_down(self, target, event);
    }

    fn dispatch_pointer_move(&mut self, event: PointerEvent) {
        GenetAppRunner::dispatch_pointer_move(self, event);
    }

    fn dispatch_pointer_up(&mut self, event: PointerEvent) {
        GenetAppRunner::dispatch_pointer_up(self, event);
    }

    fn hover_target(&self, hit: NodeId) -> Option<NodeId> {
        GenetAppRunner::hover_target(self, hit)
    }

    fn dispatch_hover(&mut self, target: NodeId, event: HoverEvent) {
        GenetAppRunner::dispatch_hover(self, target, event);
    }

    fn dispatch_wheel(&mut self, target: NodeId, event: WheelEvent) {
        GenetAppRunner::dispatch_wheel(self, target, event);
    }

    fn note_press(&mut self, target: NodeId) {
        GenetAppRunner::note_press(self, target);
    }

    fn pointer_over(&mut self, hit: Option<NodeId>) {
        GenetAppRunner::pointer_over(self, hit);
    }

    fn set_hover_delays(&mut self, delays: HoverDelays) {
        GenetAppRunner::set_hover_delays(self, delays);
    }

    fn take_focus_to_show(&mut self) -> Option<NodeId> {
        GenetAppRunner::take_focus_to_show(self)
    }

    fn take_wakes(&mut self) -> Vec<Wake> {
        GenetAppRunner::take_wakes(self)
    }

    fn dispatch_wake(&mut self, id: u64) {
        GenetAppRunner::dispatch_wake(self, id);
    }
}
