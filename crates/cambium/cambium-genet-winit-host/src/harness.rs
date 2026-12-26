use cambium::{MemoryClipboard, SharedClipboard};
use cambium_winit_a11y::{A11yAction, A11yRequest};
use genet_scripted_dom::NodeId;
use taproot::{ProbeSurface, Selector};
use winit::keyboard::{Key as WinitKey, NamedKey};

use crate::{
    CloseRequest, Host, HostHooks, HostOptions, HostState, HostWake, Init, KeyPress,
    PreferenceChoices, Preferences, Runner, ScrollAlign, ScrollIntoView, WindowCommands, WinitHost,
};
use cambium_rootstock::conformance::{Report, Waiver};
use cambium_rootstock::{cover, meristem_bounds::RootView};

pub struct Harness<State: 'static, Logic, V>
where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    host: WinitHost<State, Logic, V>,
    window: (f32, f32),
}

pub fn inert_hooks<State: 'static, Logic, V>() -> HostHooks<State, Logic, V>
where
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    HostHooks::inert()
}

impl<State, Logic, V> Harness<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub fn new(sheet: impl Into<String>, state: State, logic: Logic) -> Self {
        Self::with_hooks(
            Init {
                state,
                logic,
                sheet: sheet.into(),
                fonts: Vec::new(),
                images: Vec::new(),
            },
            inert_hooks(),
        )
    }

    pub fn with_commands(
        sheet: impl Into<String>,
        logic: Logic,
        make_state: impl FnOnce(&WindowCommands) -> State,
    ) -> Self {
        let commands = WindowCommands::new();
        let state = make_state(&commands);
        let mut harness = Self::with_hooks(
            Init {
                state,
                logic,
                sheet: sheet.into(),
                fonts: Vec::new(),
                images: Vec::new(),
            },
            inert_hooks(),
        );
        harness.host.core.s.commands = commands;
        harness
    }

    pub fn commands(&self) -> WindowCommands {
        self.host.s.commands.clone()
    }

    pub fn wake(&self) -> HostWake {
        self.host.wake.clone()
    }

    pub fn process_wake(&mut self) -> bool {
        let woke = self.host.process_wake();
        self.host.run_window_commands();
        if woke {
            self.relayout();
        }
        woke
    }

    pub fn request_close(&mut self, request: CloseRequest) {
        self.host.request_close(request);
        self.host.run_window_commands();
    }

    pub fn hidden(&self) -> bool {
        self.host.s.hidden
    }

    pub fn after_dispatch(&mut self) {
        self.host.after_dispatch();
        self.host.run_window_commands();
    }

    pub fn with_hooks(init: Init<State, Logic>, hooks: HostHooks<State, Logic, V>) -> Self {
        Self::with_hooks_and_options(init, hooks, HostOptions::default())
    }

    pub fn with_command_init(
        init: impl FnOnce(&WindowCommands) -> Init<State, Logic>,
        hooks: HostHooks<State, Logic, V>,
        options: HostOptions,
    ) -> Self {
        let commands = WindowCommands::new();
        let mut harness = Self::with_hooks_and_options(init(&commands), hooks, options);
        harness.host.core.s.commands = commands;
        harness
    }

    pub fn with_hooks_and_options(
        init: Init<State, Logic>,
        hooks: HostHooks<State, Logic, V>,
        options: HostOptions,
    ) -> Self {
        let Init {
            state,
            logic,
            sheet,
            fonts,
            images,
        } = init;
        let mut s = HostState::new();
        let dom = std::rc::Rc::new(std::cell::RefCell::new(
            genet_scripted_dom::ScriptedDom::new(),
        ));
        s.shared.sheet = sheet;
        // Tests share the machine with a person, whose clipboard this isn't.
        s.shared.clipboard = Some(SharedClipboard::new(MemoryClipboard::default()));
        s.set_resources(fonts, images);
        s.runner = Some(Runner::new(dom, logic, state));
        let wake = HostWake::new(s.wake_pending.clone(), std::sync::Arc::new(|| {}));
        Self {
            host: WinitHost::new(Host::new(options, None, hooks, s, wake)),
            window: (0.0, 0.0),
        }
    }

    pub fn layout_at(&mut self, width: f32, height: f32) {
        self.window = (width, height);
        self.host.set_surface_size(width, height);
        self.host.refresh_fit_zoom();
        let zoom = self.host.ui_zoom();
        self.host.relayout(width / zoom, height / zoom);
    }

    pub fn relayout(&mut self) {
        let (w, h) = self.window;
        if w > 0.0 && h > 0.0 {
            self.layout_at(w, h);
        }
    }

    pub fn prepare_frame(&mut self) -> bool {
        self.host.prepare_frame()
    }

    pub fn capture_portable(
        &mut self,
    ) -> Result<cambium_rootstock::PortablePaintCapture, cambium_rootstock::PortableCaptureError>
    {
        self.prepare_frame();
        self.relayout();
        self.host.capture_portable()
    }

    pub fn ui_zoom(&self) -> f32 {
        self.host.ui_zoom()
    }

    pub fn layout_scale(&self) -> f64 {
        self.host.layout_scale()
    }

    pub fn logical_size(&self) -> (f32, f32) {
        self.host.s.layout_size
    }

    pub fn relayout_profile(&self) -> crate::RelayoutProfile {
        self.host.relayout_profile()
    }

    pub fn set_ui_zoom(&mut self, zoom: f32) {
        self.host.set_ui_zoom(zoom);
        self.relayout();
    }

    pub fn step_ui_zoom(&mut self, up: bool) {
        self.host.step_ui_zoom(up);
        self.relayout();
    }

    pub fn layout_point(&self, x: f64, y: f64) -> (f32, f32) {
        self.host.layout_point(x, y)
    }

    pub fn move_to_window(&mut self, x: f64, y: f64) {
        let (x, y) = self.host.layout_point(x, y);
        self.move_to(x, y);
    }

    pub fn click_at_window(&mut self, x: f64, y: f64) {
        let (x, y) = self.host.layout_point(x, y);
        self.click_at(x, y);
    }

    pub fn clipboard(&self) -> Option<SharedClipboard> {
        self.host.s.shared.clipboard.clone()
    }

    pub fn state(&self) -> &State {
        self.runner().state()
    }

    pub fn update(&mut self, f: impl FnOnce(&mut State)) {
        if let Some(runner) = self.host.s.runner.as_mut() {
            runner.update(f);
        }
        self.relayout();
    }

    pub fn element_scroll_total(&self) -> f32 {
        let Some(layout) = self.host.s.layout.as_ref() else {
            return 0.0;
        };
        let element: f32 = layout
            .element_scroll()
            .values()
            .map(|(x, y)| x.abs() + y.abs())
            .sum();
        let (vx, vy) = layout.viewport_scroll();
        element + vx.abs() + vy.abs()
    }

    pub fn element_scroll(&self, node: NodeId) -> (f32, f32) {
        self.host
            .s
            .layout
            .as_ref()
            .and_then(|layout| layout.element_scroll().get(&node).copied())
            .unwrap_or_default()
    }

    pub fn caret_rect(&self) -> Option<(f32, f32, f32, f32)> {
        self.host.focused_caret_rect()
    }

    pub fn selection_rects(&self) -> Vec<(f32, f32, f32, f32)> {
        self.host.focused_selection_rects()
    }

    pub fn viewport_scroll(&self) -> (f32, f32) {
        self.host
            .s
            .layout
            .as_ref()
            .map_or((0.0, 0.0), |layout| layout.viewport_scroll())
    }

    pub fn leaves(&mut self) -> &mut sprigging::LeafRegistry<u64> {
        &mut self.host.s.shared.leaves
    }

    pub fn runner(&self) -> &Runner<State, Logic, V> {
        self.host.s.runner.as_ref().expect("harness has a runner")
    }

    pub fn focus(&self) -> Option<NodeId> {
        self.runner().focus()
    }

    pub fn pointer_capture(&self) -> Option<NodeId> {
        self.runner().pointer_capture()
    }

    pub fn hit(&self) -> Option<NodeId> {
        self.host.hit_at_cursor()
    }

    pub fn painted_rect(&self, node: NodeId) -> Option<(f32, f32, f32, f32)> {
        let layout = self.host.s.layout.as_ref()?;
        let dom = self.runner().dom();
        let dom_ref = dom.borrow();
        layout.painted_rect(&*dom_ref, node)
    }

    pub fn computed_value(&self, node: NodeId, property: &str) -> Option<String> {
        self.host.s.layout.as_ref()?.computed_value(node, property)
    }

    pub fn cursor(&self) -> (f32, f32) {
        self.host.s.cursor
    }

    pub fn with_dom<R>(&self, f: impl FnOnce(&genet_scripted_dom::ScriptedDom) -> R) -> R {
        let dom = self.runner().dom();
        let dom_ref = dom.borrow();
        f(&dom_ref)
    }

    pub fn with_surfaces<R>(&self, f: impl FnOnce(&[ProbeSurface<'_>]) -> R) -> R {
        let dom = self.runner().dom();
        let dom_ref = dom.borrow();
        let (w, h) = self.host.s.layout_size;
        f(&[ProbeSurface {
            name: "harness",
            dom: &dom_ref,
            rect: [0.0, 0.0, w, h],
            sheet: &self.host.s.shared.sheet,
        }])
    }

    pub fn resolve(&self, selector: &Selector) -> Option<(f32, f32)> {
        match self.resolve_target(selector)? {
            taproot::SemanticTarget::Dom(node) => self
                .painted_rect(node)
                .map(|(x, y, width, height)| (x + width / 2.0, y + height / 2.0)),
            taproot::SemanticTarget::Contributed(_) => None,
        }
    }

    fn resolve_target(&self, selector: &Selector) -> Option<taproot::SemanticTarget> {
        let layout = self.host.s.layout.as_ref()?;
        let projection = self.semantic_projection();
        let dom = self.runner().dom();
        let dom = dom.borrow();
        let lookup = taproot::AccessKitLookup::new(&projection.tree, |id| projection.dom_node(id));
        taproot::matching_prefer_exact_with_lookup(&dom, selector, &lookup)
            .into_iter()
            .find(|target| match target {
                taproot::SemanticTarget::Dom(node) => {
                    layout.rendered_visible(&*dom, *node) && self.painted_rect(*node).is_some()
                },
                taproot::SemanticTarget::Contributed(id) => {
                    projection.produced_action(*id).is_some()
                },
            })
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        self.host.pointer_moved(x, y);
    }

    pub fn pointer_left(&mut self) {
        self.host.pointer_left();
    }

    /// However soon a press follows another, text takes it as the first.
    pub fn press_at(&mut self, x: f32, y: f32) {
        self.host.place_pointer(x, y);
        self.host.presses = Default::default();
        self.host.press_left();
        self.host.run_window_commands();
    }

    /// The last of `count` presses in one place: the second takes a word, the third a paragraph.
    pub fn press_again_at(&mut self, x: f32, y: f32, count: u8) {
        self.host.place_pointer(x, y);
        self.host.press_again(count);
        self.host.run_window_commands();
    }

    pub fn right_press_at(&mut self, x: f32, y: f32) {
        self.host.place_pointer(x, y);
        self.host.press_right();
        self.host.run_window_commands();
    }

    pub fn right_click_at(&mut self, x: f32, y: f32) {
        self.right_press_at(x, y);
        self.relayout();
    }

    pub fn right_click_on(&mut self, selector: &Selector) -> bool {
        let Some(taproot::SemanticTarget::Dom(node)) = self.resolve_target(selector) else {
            return false;
        };
        let Some((x, y, width, height)) = self.painted_rect(node) else {
            return false;
        };
        let (x, y) = (x + width / 2.0, y + height / 2.0);
        self.assert_uncovered("right_click_on", selector, node, x, y);
        self.right_click_at(x, y);
        true
    }

    pub fn app_region_at(&self, x: f32, y: f32) -> crate::AppRegion {
        self.host.app_region_at(x, y)
    }

    pub fn performed(&self) -> &[crate::WindowCommand] {
        &self.host.performed
    }

    pub fn release_at(&mut self, x: f32, y: f32) {
        self.host.place_pointer(x, y);
        self.host.release();
        self.host.run_window_commands();
    }

    pub fn click_at(&mut self, x: f32, y: f32) {
        self.press_at(x, y);
        self.release_at(x, y);
    }

    pub fn click_on(&mut self, selector: &Selector) -> bool {
        let Some(target) = self.resolve_target(selector) else {
            return false;
        };
        let node = match target {
            taproot::SemanticTarget::Dom(node) => node,
            taproot::SemanticTarget::Contributed(id) => {
                let projection = self.semantic_projection();
                let Some(action) = projection.produced_action(id) else {
                    return false;
                };
                let result =
                    self.host
                        .apply_a11y_requests(&[cambium_rootstock::A11yRequest::produced(
                            cambium_rootstock::A11yAction::Click,
                            action.clone(),
                        )]);
                self.relayout();
                return result == [cambium_rootstock::A11yDispatch::Handled];
            },
        };
        self.host.s.pending_scroll.push(
            ScrollIntoView {
                node,
                align: ScrollAlign::Nearest,
            }
            .into(),
        );
        self.relayout();
        let Some((x, y, width, height)) = self.visible_rect(node) else {
            return false;
        };
        let (x, y) = (x + width / 2.0, y + height / 2.0);
        self.assert_uncovered("click_on", selector, node, x, y);
        self.click_at(x, y);
        self.relayout();
        true
    }

    fn assert_uncovered(&self, verb: &str, selector: &Selector, target: NodeId, x: f32, y: f32) {
        let hit = self.host.hit_at(x, y);
        let behind = self.runner().unavailable(target) == Some(cambium::Unavailable::Behind);
        let dialog = self.runner().modal_scope().filter(|_| behind);
        let dom = self.runner().dom();
        let dom = dom.borrow();
        let in_the_way = match dialog {
            Some(dialog) => Some(format!("behind {}", cover::describe(&*dom, dialog))),
            None => {
                cover::covered_by(&*dom, target, hit).map(|cover| format!("covered by {cover}"))
            },
        };
        if let Some(in_the_way) = in_the_way {
            let target = cover::describe(&*dom, target);
            panic!("{verb}({selector:?}) at ({x:.1}, {y:.1}): {target} is {in_the_way}");
        }
    }

    /// What was done to the window, and what came of it.
    pub fn history(&self) -> &cambium::history::History {
        self.host.history()
    }

    pub fn history_mut(&mut self) -> &mut cambium::history::History {
        self.host.history_mut()
    }

    /// Checks the window against WCAG 2.2 and ARIA. It has to be laid out.
    pub fn conformance(&mut self, waivers: &[Waiver]) -> Report {
        self.relayout();
        self.host.conformance(None, waivers).expect("laid out")
    }

    pub fn visible_rect(&self, node: NodeId) -> Option<(f32, f32, f32, f32)> {
        let layout = self.host.s.layout.as_ref()?;
        let dom = self.runner().dom();
        let dom_ref = dom.borrow();
        layout.visible_rect(&*dom_ref, node)
    }

    pub fn wheel(&mut self, dx: f32, dy: f32) {
        self.host.wheel(dx, dy);
        self.relayout();
    }

    pub fn wheel_at(&mut self, x: f32, y: f32, dx: f32, dy: f32) {
        self.host.wheel_at(x, y, dx, dy);
        self.relayout();
    }

    pub fn touch_start(&mut self, id: i32, x: f32, y: f32, timestamp_ms: f64) {
        self.host.touch_start(id, x, y, timestamp_ms);
        self.relayout();
    }

    pub fn touch_move(&mut self, id: i32, x: f32, y: f32, timestamp_ms: f64) {
        self.host.touch_move(id, x, y, timestamp_ms);
        self.relayout();
    }

    pub fn touch_end(&mut self, id: i32, x: f32, y: f32, timestamp_ms: f64) {
        self.host.touch_end(id, x, y, timestamp_ms);
        self.relayout();
    }

    pub fn touch_cancel(&mut self, id: i32) {
        self.host.touch_cancel(id);
        self.relayout();
    }

    /// Whether the window is the one in use.
    pub fn set_window_focus(&mut self, focused: bool) {
        self.host.set_window_focus(focused);
        self.relayout();
    }

    /// Holds the clock that button presses move by, until the next call.
    pub fn set_press_clock(&mut self, now_ms: f64) {
        self.host.set_press_clock(now_ms);
        self.relayout();
    }

    pub fn step_touch_inertia(&mut self, now_ms: f64) -> bool {
        let active = self.host.step_touch_inertia(now_ms);
        self.relayout();
        active
    }

    /// Has the window say this of the system. A test never sees the preferences of whoever runs it.
    pub fn set_system_preferences(&mut self, system: Preferences) {
        self.host.set_system_preferences(system);
        self.relayout();
    }

    pub fn set_preference_choices(&mut self, choices: PreferenceChoices) {
        self.host.set_preference_choices(choices);
        self.relayout();
    }

    pub fn preferences(&self) -> Preferences {
        self.host.preferences()
    }

    pub fn scrollbars(&self) -> Vec<cambium_rootstock::ScrollbarGeometry> {
        let Some(layout) = self.host.s.layout.as_ref() else {
            return Vec::new();
        };
        let dom = self.runner().dom();
        let dom_ref = dom.borrow();
        layout.scrollbars(&*dom_ref)
    }

    pub fn wheel_from_winit(&mut self, delta: winit::event::MouseScrollDelta, scale_factor: f64) {
        let (dx, dy) = genet_winit_host::wheel_delta_from_winit_logical(delta, scale_factor);
        self.host.wheel(dx, dy);
        self.relayout();
    }

    pub fn set_modifiers(&mut self, modifiers: crate::Modifiers) {
        self.host.s.modifiers = modifiers;
    }

    pub fn key(&mut self, key: WinitKey) {
        let modifiers = self.host.s.modifiers;
        self.press_key(&KeyPress::new(crate::key_from_winit(&key)).with_modifiers(modifiers));
    }

    pub fn key_injected(&mut self, text: &str) {
        let modifiers = self.host.s.modifiers;
        self.press_key(&KeyPress {
            key: crate::Key::Unidentified,
            text: Some(text.to_string()),
            modifiers,
            repeat: false,
        });
    }

    pub fn press_key(&mut self, press: &KeyPress) {
        self.host.key(press);
        self.host.run_window_commands();
        self.relayout();
    }

    pub fn key_named(&mut self, named: NamedKey) {
        self.key(WinitKey::Named(named));
    }

    pub fn key_char(&mut self, c: &str) {
        self.key(WinitKey::Character(c.into()));
    }

    pub fn tab(&mut self, forward: bool) {
        self.hold_tab(forward);
        self.release_tab();
    }

    pub fn hold_tab(&mut self, forward: bool) {
        self.press_key(
            &KeyPress::named(crate::NamedKey::Tab).with_modifiers(crate::Modifiers {
                shift: !forward,
                ..crate::Modifiers::NONE
            }),
        );
    }

    pub fn release_tab(&mut self) {
        self.host
            .key_released(&crate::Key::Named(crate::NamedKey::Tab));
    }

    pub fn tab_held(&self) -> bool {
        self.host.s.tab_held
    }

    pub fn a11y_tree(
        &self,
    ) -> (
        accesskit::TreeUpdate,
        std::collections::HashMap<accesskit::NodeId, NodeId>,
    ) {
        let core = &self.host.core;
        let (Some(runner), Some(layout)) = (core.s.runner.as_ref(), core.s.layout.as_ref()) else {
            panic!("a11y_tree needs a laid-out harness: call layout_at first");
        };
        let dom = runner.dom();
        let dom_ref = dom.borrow();
        cambium_winit_a11y::project_tree(
            &*dom_ref,
            layout,
            &core.s.shared.leaves,
            &core.s.shared.producers,
            core.s.last_focus,
        )
    }

    pub fn a11y_projection(&self) -> cambium_rootstock::DocumentA11yProjection {
        let core = &self.host.core;
        let (Some(runner), Some(layout)) = (core.s.runner.as_ref(), core.s.layout.as_ref()) else {
            panic!("a11y_projection needs a laid-out harness: call layout_at first");
        };
        let dom = runner.dom();
        let dom_ref = dom.borrow();
        cambium_rootstock::document_projection(
            &cambium_rootstock::WindowDom::document(&dom_ref),
            layout,
            core.s.last_focus,
        )
    }

    pub fn semantic_projection(&self) -> cambium_rootstock::SemanticProjection {
        let core = &self.host.core;
        let (Some(runner), Some(layout)) = (core.s.runner.as_ref(), core.s.layout.as_ref()) else {
            panic!("semantic_projection needs a laid-out harness: call layout_at first");
        };
        let dom = runner.dom();
        let dom = dom.borrow();
        cambium_rootstock::project_semantics(
            &cambium_rootstock::WindowDom::document(&dom),
            layout,
            &core.s.shared.leaves,
            &core.s.shared.producers,
            core.s.last_focus,
        )
    }

    pub fn set_file_chooser(&mut self, files: Box<dyn cambium_rootstock::FileChooser>) {
        self.host.core.s.files = Some(files);
    }

    pub fn deliver_files(&mut self) -> bool {
        let delivered = self.host.deliver_files();
        self.relayout();
        delivered
    }

    pub fn supply_files(&mut self, node: NodeId, event: cambium::FileEvent) {
        if let Some(runner) = self.host.core.s.runner.as_mut() {
            runner.dispatch_file(node, event);
        }
        self.after_dispatch();
        self.relayout();
    }

    pub fn a11y_dom_node(&mut self, id: accesskit::NodeId) -> Option<NodeId> {
        let (_, map) = self.a11y_tree();
        map.get(&id).copied()
    }

    pub fn a11y_request(
        &mut self,
        action: A11yAction,
        node: NodeId,
    ) -> cambium_rootstock::A11yDispatch {
        let result = self
            .host
            .apply_a11y_requests(&[A11yRequest::node(action, node)])
            .remove(0);
        self.relayout();
        result
    }

    pub fn a11y_produced_actions(
        &mut self,
    ) -> std::collections::HashMap<accesskit::NodeId, cambium_rootstock::ProducedAction> {
        let core = &mut self.host.core;
        let (Some(runner), Some(layout)) = (core.s.runner.as_ref(), core.s.layout.as_ref()) else {
            panic!("a11y_produced_actions needs a laid-out harness: call layout_at first");
        };
        let dom = runner.dom();
        let dom_ref = dom.borrow();
        let (_, _, produced) = cambium_winit_a11y::project_tree_with_actions(
            &*dom_ref,
            layout,
            &mut core.s.shared.leaves,
            &mut core.s.shared.producers,
            core.s.last_focus,
        );
        produced
    }

    pub fn a11y_produced_request(
        &mut self,
        action: A11yAction,
        produced: cambium_rootstock::ProducedAction,
    ) -> cambium_rootstock::A11yDispatch {
        let result = self
            .host
            .apply_a11y_requests(&[A11yRequest::produced(action, produced)])
            .remove(0);
        self.relayout();
        result
    }

    pub fn a11y_set_value(&mut self, node: NodeId, value: f64) -> cambium_rootstock::A11yDispatch {
        self.a11y_request(A11yAction::SetValue(value), node)
    }

    pub fn scaled_a11y_tree(&mut self) -> accesskit::TreeUpdate {
        let layout_scale = self.host.layout_scale();
        let (mut tree, _) = self.a11y_tree();
        let dom = self.runner().dom();
        let dom_ref = dom.borrow();
        cambium_winit_a11y::scale_tree_to_window(&mut tree, &*dom_ref, layout_scale);
        drop(dom_ref);
        tree
    }

    pub fn signal_a11y_wake(&self) {
        (self.host.a11y_waker())();
    }

    pub fn idle_policy(&mut self) -> crate::IdlePolicy {
        self.host.idle_policy(cambium_rootstock::Instant::now())
    }

    pub fn close_requested(&self) -> bool {
        self.host.s.close_requested
    }

    pub fn drain_pointer(&mut self) {
        self.host.drain_pointer();
    }

    pub fn observe_presentation(&mut self, frame: cambium_rootstock::PresentedFrame) {
        self.host.observe_presentation(frame);
    }

    pub fn after_frame(&mut self) {
        self.host.deliver_files();
        self.host.with_ctx(crate::Hook::AfterFrame);
    }
}
