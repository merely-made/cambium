use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use cambium::{
    DispatchOutcome, DomHandle, FileEvent, FileRequest, GenetMultiRunner, HoverDelays, HoverEvent,
    KeyEvent, Operation, OperationKind, PointerClick, PointerEvent, ProjectionId, TextCommand,
    Unavailable, ValueEvent, Wake, WheelEvent,
};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{DomMutation, LayoutDom as _, LayoutDomMut as _};

use crate::meristem_bounds::RootView;
use crate::tree::sealed;
use crate::{AppShared, Host, HostHooks, HostOptions, HostTree};

pub type MultiRunner<State, Logic, V> = GenetMultiRunner<State, Logic, V, ()>;

pub struct WindowTree<State: 'static, Logic, V>
where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    runner: MultiRunner<State, Logic, V>,
    router: MutationRouter,
    requests: WindowRequests,
    window: ProjectionId,
}

#[derive(Default)]
pub struct WindowRequests {
    pub opened: Vec<(ProjectionId, HostOptions)>,
    pub closed: Vec<ProjectionId>,
    pub redraws: Vec<ProjectionId>,
}

impl<State, Logic, V> WindowTree<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    pub fn window(&self) -> ProjectionId {
        self.window
    }

    pub fn open(&mut self, logic: Logic, options: HostOptions) -> ProjectionId {
        let dom = HostTree::dom(self);
        let id = self.runner.push_forest_projection(dom, logic);
        self.requests.opened.push((id, options));
        id
    }

    pub fn close(&mut self, id: ProjectionId) {
        if !self.requests.closed.contains(&id) {
            self.requests.closed.push(id);
        }
    }

    pub fn redraw(&mut self, id: ProjectionId) {
        if !self.requests.redraws.contains(&id) {
            self.requests.redraws.push(id);
        }
    }

    pub fn multi(&self) -> &MultiRunner<State, Logic, V> {
        &self.runner
    }

    pub fn update_local(&mut self, f: impl FnOnce(&mut State)) {
        self.runner.update_local(self.window, f);
    }
}

impl<State, Logic, V> sealed::Sealed for WindowTree<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
}

impl<State, Logic, V> HostTree<State> for WindowTree<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    fn dom(&self) -> DomHandle {
        self.runner
            .dom(self.window)
            .expect("a lent tree's window is live")
    }

    fn root(&self) -> NodeId {
        self.runner
            .root(self.window)
            .expect("a lent tree's window is live")
    }

    fn mount(&self) -> NodeId {
        self.runner
            .window_root(self.window)
            .expect("a lent tree's window is live")
    }

    fn state(&self) -> &State {
        self.runner.state()
    }

    fn update(&mut self, f: impl FnOnce(&mut State)) {
        self.runner.update(f);
    }

    fn drain_mutations(&mut self, out: &mut Vec<DomMutation<NodeId>>) {
        self.router.drain(&self.runner, self.window, out);
    }

    fn focus(&self) -> Option<NodeId> {
        self.runner.focus(self.window)
    }

    fn set_focus(&mut self, node: Option<NodeId>) {
        self.runner.set_focus(self.window, node);
    }

    fn focus_shows(&self) -> bool {
        self.runner.focus_shows(self.window)
    }

    fn show_focus(&mut self) {
        self.runner.show_focus(self.window);
    }

    fn focusables(&self) -> Vec<NodeId> {
        self.runner.focusables(self.window)
    }

    fn tab_stops(&self) -> Vec<NodeId> {
        self.runner.tab_stops(self.window)
    }

    fn default_prevented(&self) -> bool {
        self.runner.default_prevented(self.window)
    }

    fn outcome(&self) -> DispatchOutcome {
        self.runner.outcome(self.window)
    }

    fn takes_click(&self, node: NodeId) -> bool {
        self.runner.takes_click(self.window, node)
    }

    fn takes_edit(&self, node: NodeId) -> bool {
        self.runner.takes_edit(self.window, node)
    }

    fn takes_value(&self, node: NodeId) -> bool {
        self.runner.takes_value(self.window, node)
    }

    fn takes_operation(&self, node: NodeId, kind: OperationKind) -> bool {
        self.runner.takes_operation(self.window, node, kind)
    }

    fn operation_target(&self, hit: NodeId, kind: OperationKind) -> Option<NodeId> {
        self.runner.operation_target(self.window, hit, kind)
    }

    fn focus_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.focus_target(self.window, hit)
    }

    fn unavailable(&self, node: NodeId) -> Option<Unavailable> {
        self.runner.unavailable(self.window, node)
    }

    fn modal_scope(&self) -> Option<NodeId> {
        self.runner.modal_scope(self.window)
    }

    fn open_layers(&self) -> Vec<cambium::OpenOver> {
        self.runner.open_layers(self.window)
    }

    fn move_layer(&mut self, node: NodeId, shift: cambium::Shift, margins: [f32; 4]) {
        self.runner.move_layer(self.window, node, shift, margins);
    }

    fn dispatch_activation(&mut self, target: NodeId, event: PointerClick) {
        self.runner.dispatch_activation(self.window, target, event);
    }

    fn dispatch_operation<E: Operation>(&mut self, target: NodeId, event: E) {
        self.runner.dispatch_operation(self.window, target, event);
    }

    fn dispatch_edit(&mut self, target: NodeId, edit: TextCommand) {
        self.runner.dispatch_edit(self.window, target, edit);
    }

    fn pointer_capture_owner(&self) -> Option<(i32, cambium::PointerButton)> {
        self.runner.pointer_capture_owner(self.window)
    }

    fn pointer_capture(&self) -> Option<NodeId> {
        self.runner.pointer_capture(self.window)
    }

    fn pointer_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.pointer_target(self.window, hit)
    }

    fn wheel_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.wheel_target(self.window, hit)
    }

    fn take_file_request(&mut self) -> Option<FileRequest> {
        self.runner.take_file_request(self.window)
    }

    fn dispatch_click(&mut self, target: NodeId, event: PointerClick) {
        self.runner.dispatch_click(self.window, target, event);
    }

    fn dispatch_press(&mut self, target: NodeId) {
        self.runner.dispatch_press(self.window, target);
    }

    fn dispatch_click_after_press(&mut self, target: NodeId, event: PointerClick) {
        self.runner
            .dispatch_click_after_press(self.window, target, event);
    }

    fn click_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.click_target(self.window, hit)
    }

    fn dispatch_value(&mut self, target: NodeId, event: ValueEvent) {
        self.runner.dispatch_value(self.window, target, event);
    }

    fn dispatch_file(&mut self, target: NodeId, event: FileEvent) {
        self.runner.dispatch_file(self.window, target, event);
    }

    fn dispatch_key(&mut self, event: KeyEvent) {
        self.runner.dispatch_key(self.window, event);
    }

    fn dispatch_pointer_down(&mut self, target: NodeId, event: PointerEvent) {
        self.runner
            .dispatch_pointer_down(self.window, target, event);
    }

    fn dispatch_pointer_move(&mut self, event: PointerEvent) {
        self.runner.dispatch_pointer_move(self.window, event);
    }

    fn dispatch_pointer_up(&mut self, event: PointerEvent) {
        self.runner.dispatch_pointer_up(self.window, event);
    }

    fn hover_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.hover_target(self.window, hit)
    }

    fn dispatch_hover(&mut self, target: NodeId, event: HoverEvent) {
        self.runner.dispatch_hover(self.window, target, event);
    }

    fn dispatch_wheel(&mut self, target: NodeId, event: WheelEvent) {
        self.runner.dispatch_wheel(self.window, target, event);
    }

    fn note_press(&mut self, target: NodeId) {
        self.runner.note_press(self.window, target);
    }

    fn pointer_over(&mut self, hit: Option<NodeId>) {
        self.runner.pointer_over(self.window, hit);
    }

    fn set_hover_delays(&mut self, delays: HoverDelays) {
        self.runner.set_hover_delays(self.window, delays);
    }

    fn take_focus_to_show(&mut self) -> Option<NodeId> {
        self.runner.take_focus_to_show(self.window)
    }

    fn take_wakes(&mut self) -> Vec<Wake> {
        self.runner.take_wakes(self.window)
    }

    fn dispatch_wake(&mut self, id: u64) {
        self.runner.dispatch_wake(self.window, id);
    }
}

#[derive(Default)]
pub(crate) struct MutationRouter {
    queues: HashMap<ProjectionId, Vec<DomMutation<NodeId>>>,
}

impl MutationRouter {
    fn drain<State, Logic, V>(
        &mut self,
        runner: &MultiRunner<State, Logic, V>,
        window: ProjectionId,
        out: &mut Vec<DomMutation<NodeId>>,
    ) where
        State: 'static,
        Logic: FnMut(&State) -> V,
        V: RootView<State>,
    {
        self.collect(runner);
        if let Some(queue) = self.queues.get_mut(&window) {
            out.append(queue);
        }
    }

    pub(crate) fn collect<State, Logic, V>(
        &mut self,
        runner: &MultiRunner<State, Logic, V>,
    ) -> HashSet<ProjectionId>
    where
        State: 'static,
        Logic: FnMut(&State) -> V,
        V: RootView<State>,
    {
        let mut touched = HashSet::new();
        let Some(first) = runner.projection_ids().next() else {
            return touched;
        };
        let dom = runner.dom(first).expect("a live projection has a document");
        let mut drained = Vec::new();
        dom.borrow_mut().drain_mutations(&mut drained);
        if drained.is_empty() {
            return touched;
        }
        let roots: Vec<(ProjectionId, NodeId)> = runner
            .projection_ids()
            .filter_map(|id| runner.window_root(id).map(|root| (id, root)))
            .collect();
        let dom = dom.borrow();
        let window_of = |node: NodeId| -> Option<ProjectionId> {
            let mut current = Some(node);
            while let Some(id) = current {
                if !dom.is_live(id) {
                    return None;
                }
                if let Some(&(window, _)) = roots.iter().find(|(_, root)| *root == id) {
                    return Some(window);
                }
                current = dom.parent(id);
            }
            None
        };
        for mutation in drained {
            let mut windows = Vec::new();
            let mut placed = true;
            for place in crate::window_dom::changed_places(&mutation) {
                match window_of(place) {
                    Some(window) => windows.push(window),
                    None => placed = false,
                }
            }
            if !placed {
                windows = roots.iter().map(|(window, _)| *window).collect();
            }
            windows.sort_by_key(|window| window.0);
            windows.dedup();
            for window in windows {
                self.queues
                    .entry(window)
                    .or_default()
                    .push(mutation.clone());
                touched.insert(window);
            }
        }
        touched
    }

    pub(crate) fn pending(&self) -> HashSet<ProjectionId> {
        self.queues
            .iter()
            .filter(|(_, queue)| !queue.is_empty())
            .map(|(window, _)| *window)
            .collect()
    }

    pub(crate) fn forget(&mut self, window: ProjectionId) {
        self.queues.remove(&window);
    }
}

pub trait WindowSlot<State: 'static, Logic, V>
where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    fn host(&self) -> &Host<State, Logic, V, WindowTree<State, Logic, V>>;
    fn host_mut(&mut self) -> &mut Host<State, Logic, V, WindowTree<State, Logic, V>>;
}

impl<State, Logic, V> WindowSlot<State, Logic, V>
    for Host<State, Logic, V, WindowTree<State, Logic, V>>
where
    State: 'static,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    fn host(&self) -> &Self {
        self
    }

    fn host_mut(&mut self) -> &mut Self {
        self
    }
}

pub struct MultiHost<
    State: 'static,
    Logic,
    V,
    W = Host<State, Logic, V, WindowTree<State, Logic, V>>,
> where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    tree: Option<(MultiRunner<State, Logic, V>, MutationRouter, WindowRequests)>,
    shared: AppShared,
    hooks: HostHooks<State, Logic, V, WindowTree<State, Logic, V>>,
    dom: DomHandle,
    windows: Vec<Option<W>>,
}

impl<State, Logic, V, W> MultiHost<State, Logic, V, W>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
    W: WindowSlot<State, Logic, V>,
{
    pub fn new(
        state: State,
        shared: AppShared,
        hooks: HostHooks<State, Logic, V, WindowTree<State, Logic, V>>,
    ) -> Self {
        Self {
            tree: Some((
                MultiRunner::new(state),
                MutationRouter::default(),
                WindowRequests::default(),
            )),
            shared,
            hooks,
            dom: Rc::new(RefCell::new(ScriptedDom::new())),
            windows: Vec::new(),
        }
    }

    pub fn open(&mut self, logic: Logic, window: W) -> ProjectionId {
        let (runner, ..) = self.tree.as_mut().expect("windows open between turns");
        let id = runner.push_forest_projection(self.dom.clone(), logic);
        self.attach(id, window);
        id
    }

    pub fn attach(&mut self, id: ProjectionId, window: W) {
        if self.windows.len() <= id.0 {
            self.windows.resize_with(id.0 + 1, || None);
        }
        self.windows[id.0] = Some(window);
    }

    pub fn take_requests(&mut self) -> WindowRequests {
        let (.., requests) = self.tree.as_mut().expect("asked between turns");
        std::mem::take(requests)
    }

    pub fn close(&mut self, id: ProjectionId) -> Option<W> {
        let (runner, router, _) = self.tree.as_mut().expect("windows close between turns");
        runner.remove_projection(id);
        router.forget(id);
        let dom = self.dom.borrow();
        let core = self.shared.render_core.clone();
        self.shared.producers.retire_orphans(
            |node| crate::window_dom::ancestor_or_self(&dom, node, dom.document()),
            core.as_deref(),
        );
        drop(dom);
        self.windows.get_mut(id.0).and_then(Option::take)
    }

    /// The windows that need a frame because the app changed its looks from another one.
    pub fn behind_on_looks(&self) -> Vec<ProjectionId> {
        self.windows()
            .filter(|&id| {
                self.slot(id)
                    .is_some_and(|window| window.host().is_behind_on_looks(&self.shared))
            })
            .collect()
    }

    pub fn slot(&self, id: ProjectionId) -> Option<&W> {
        self.windows.get(id.0).and_then(Option::as_ref)
    }

    pub fn slot_mut(&mut self, id: ProjectionId) -> Option<&mut W> {
        self.windows.get_mut(id.0).and_then(Option::as_mut)
    }

    pub fn windows(&self) -> impl Iterator<Item = ProjectionId> + '_ {
        self.windows
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| slot.as_ref().map(|_| ProjectionId(index)))
    }

    pub fn state(&self) -> &State {
        self.tree
            .as_ref()
            .expect("the state is read between turns")
            .0
            .state()
    }

    pub fn dom(&self) -> DomHandle {
        self.dom.clone()
    }

    pub fn window_root(&self, id: ProjectionId) -> Option<NodeId> {
        self.tree.as_ref()?.0.window_root(id)
    }

    pub fn touched_windows(&mut self) -> HashSet<ProjectionId> {
        let (runner, router, _) = self.tree.as_mut().expect("asked between turns");
        router.collect(runner);
        router.pending()
    }

    pub fn with_window<R>(&mut self, id: ProjectionId, f: impl FnOnce(&mut W) -> R) -> Option<R> {
        let held_elsewhere: HashSet<u64> = self
            .windows
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != id.0)
            .filter_map(|(_, slot)| slot.as_ref())
            .flat_map(|window| window.host().s.leaf_keys.iter().copied())
            .collect();
        let window = self.windows.get_mut(id.0)?.as_mut()?;
        let (runner, router, requests) = self.tree.take().expect("turns do not nest");
        let host = window.host_mut();
        host.s.runner = Some(WindowTree {
            runner,
            router,
            requests,
            window: id,
        });
        self.shared.held_elsewhere = held_elsewhere;
        std::mem::swap(&mut host.s.shared, &mut self.shared);
        std::mem::swap(&mut host.hooks, &mut self.hooks);
        host.settle_preferences();
        let result = f(window);
        let host = window.host_mut();
        std::mem::swap(&mut host.hooks, &mut self.hooks);
        std::mem::swap(&mut host.s.shared, &mut self.shared);
        let tree = host.s.runner.take().expect("a turn hands its tree back");
        self.tree = Some((tree.runner, tree.router, tree.requests));
        Some(result)
    }
}
