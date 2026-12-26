use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use cambium::{GenetAppRunner, TextInput};
use cambium_winit::ScrollbarFade;
use genet_render_host::RenderCore;
use genet_scripted_dom::NodeId;
use netrender::NetrenderOptions;

use crate::meristem_bounds::RootView;
use crate::wake::HostWake;
use crate::{Accessibility, HostWindow, Surface, WindowCommands, WindowGeometry};
use crate::{HostTree, OwnedLayout, ScrollAlign, ScrollTarget};
use crate::{KeyPress, Modifiers};

pub type Runner<State, Logic, V> = GenetAppRunner<State, Logic, V, ()>;

fn next_host_identity() -> u64 {
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |next| {
        next.checked_add(1)
    })
    .expect("host identity exhausted") as u64
}

pub const ZOOM_LADDER: [f32; 13] = [
    0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0,
];

const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 10.0;

pub fn ladder_step(zoom: f32, up: bool) -> f32 {
    const EPS: f32 = 1e-3;
    let ends = (ZOOM_LADDER[0], ZOOM_LADDER[ZOOM_LADDER.len() - 1]);
    if up {
        ZOOM_LADDER
            .iter()
            .copied()
            .find(|rung| *rung > zoom + EPS)
            .unwrap_or(ends.1)
    } else {
        ZOOM_LADDER
            .iter()
            .rev()
            .copied()
            .find(|rung| *rung < zoom - EPS)
            .unwrap_or(ends.0)
    }
}

pub fn fit_zoom(design: (f32, f32), available: (f32, f32)) -> f32 {
    let ratio = |available: f32, design: f32| {
        if design > 0.0 {
            available / design
        } else {
            1.0
        }
    };
    ratio(available.0, design.0)
        .min(ratio(available.1, design.1))
        .clamp(MIN_ZOOM, MAX_ZOOM)
}

#[cfg(test)]
#[path = "host/zoom_tests.rs"]
mod zoom_tests;

#[cfg(test)]
#[path = "host/window_frame_tests.rs"]
mod window_frame_tests;

pub struct FocusedTextSlot<State> {
    pub node: NodeId,
    pub get: Box<dyn Fn(&State) -> &TextInput>,
    pub get_mut: Box<dyn Fn(&mut State) -> &mut TextInput>,
}

pub const HOST_WHEEL_LINE_PX: f32 = 48.0;

pub struct AppCtx<'a, State: 'static, Logic, V, T = Runner<State, Logic, V>>
where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    pub runner: &'a mut T,
    pub(crate) layout: Option<&'a OwnedLayout>,
    pub window: Option<&'a dyn HostWindow>,
    pub logical_size: (f32, f32),
    pub ui_zoom: f32,
    /// Each hook hears of a change once.
    pub zoom_changed: bool,
    pub set_ui_zoom: &'a mut Option<f32>,
    /// What the system asks for, over which goes what the app has chosen.
    pub preferences: Preferences,
    /// What the system alone asks for, which a page of settings can say.
    pub system_preferences: Preferences,
    /// Each hook hears of a change to one of them once.
    pub preferences_changed: bool,
    pub set_preferences: &'a mut Option<PreferenceChoices>,
    pub leaves: &'a mut sprigging::LeafRegistry<u64>,
    pub files: &'a mut Option<Box<dyn crate::FileChooser>>,
    /// What copy, cut and paste in text fields use.
    pub clipboard: &'a mut Option<cambium::SharedClipboard>,
    pub producers: &'a mut crate::ProducerRegistry,
    pub set_sheet: &'a mut Option<String>,
    pub close: &'a mut bool,
    pub wake: &'a HostWake,
    pub capture: &'a mut Option<CaptureFn>,
    pub presentation_observer: &'a mut Option<PresentationObserver<State, Logic, V, T>>,
    pub capture_stamped: &'a mut Option<StampedCaptureFn>,
    pub capture_paint: &'a mut Option<PaintCaptureFn>,
    pub pointer: &'a mut Vec<HostPointer>,
    pub(crate) a11y: &'a mut Vec<crate::QueuedA11y>,
    pub(crate) checks: &'a mut Vec<crate::conformance::QueuedCheck>,
    pub(crate) a11y_owner: &'a Rc<std::cell::Cell<bool>>,
    pub(crate) a11y_publication: crate::A11yPublicationSnapshot,
    pub(crate) scroll: &'a mut Vec<ScrollRequest>,
    pub window_commands: &'a WindowCommands,
    pub render_core: Option<&'a Arc<RenderCore>>,
    pub geometry: Option<WindowGeometry>,
    pub frame_profile: Option<FrameProfile>,
    pub presentation: Option<PresentedFrame>,
    /// What was done to this window lately. It is kept there and nowhere else.
    pub history: &'a mut cambium::history::History,
    /// Whether something is being answered now, which what is done here then belongs to.
    pub(crate) is_answering: bool,
    pub(crate) since: crate::Instant,
}

pub struct Init<State, Logic> {
    pub state: State,
    pub logic: Logic,
    pub sheet: String,
    pub fonts: Vec<HostFont>,
    pub images: Vec<HostImage>,
}

#[derive(Clone, Debug)]
pub struct HostFont {
    pub family: Option<String>,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct HostImage {
    pub url: String,
    pub bytes: Vec<u8>,
}

type InitFn<State, Logic> =
    Box<dyn FnOnce(&dyn HostWindow, &WindowCommands, &HostWake) -> Init<State, Logic>>;

pub fn env_size(key: &str) -> Option<f64> {
    std::env::var(key)
        .ok()?
        .parse::<f64>()
        .ok()
        .filter(|v| *v > 0.0)
}

pub struct AppShared {
    pub render_core: Option<Arc<RenderCore>>,
    pub render_recovery: Option<Arc<genet_render_host::SharedRenderCore>>,
    pub sheet: String,
    pub fonts: Vec<HostFont>,
    pub images: std::collections::HashMap<String, Vec<u8>>,
    pub leaves: sprigging::LeafRegistry<u64>,
    pub producers: crate::ProducerRegistry,
    pub rendered: sprigging::RenderedLeaves,
    pub leaf_fragments: std::collections::HashMap<u64, (u64, u64)>,
    pub clipboard: Option<cambium::SharedClipboard>,
    pub(crate) sheet_generation: u64,
    pub(crate) preference_choices: Option<PreferenceChoices>,
    pub(crate) held_elsewhere: std::collections::HashSet<u64>,
}

#[must_use = "drop the disposal guard outside the host borrow"]
pub struct HostDisposal {
    #[cfg(not(target_arch = "wasm32"))]
    pending_native: Option<crate::presentation::native::PendingFrame>,
    #[cfg(not(target_arch = "wasm32"))]
    native_waiter: Option<genet_render_host::NativeFrameWaiter>,
    producers: Option<crate::ProducerRegistry>,
    fragments: std::collections::HashMap<u64, (u64, u64)>,
    driver: Option<Box<dyn crate::PresentationDriver>>,
    surface: Option<Box<dyn Surface>>,
    core: Option<Arc<RenderCore>>,
    subscription: Option<genet_render_host::RecoverySubscription>,
    owner: Option<Arc<genet_render_host::SharedRenderCore>>,
    capture: Option<CaptureFn>,
    stamped: Option<StampedCaptureFn>,
    paint: Option<PaintCaptureFn>,
    a11y_observer: Option<Box<dyn FnMut(crate::A11yPublicationSnapshot)>>,
    a11y_notice: Option<crate::A11yPublicationSnapshot>,
}

pub struct HostState<State: 'static, Logic, V, T = Runner<State, Logic, V>>
where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    pub window: Option<Box<dyn HostWindow>>,
    pub titlebar_published: Option<(crate::TitlebarInsets, f32)>,
    pub titlebar_sheet: String,
    pub surface: Option<Box<dyn Surface>>,
    pub presentation_driver: Option<Box<dyn crate::PresentationDriver>>,
    pub recovery_status: Option<genet_render_host::RecoveryStatus>,
    pub last_presentation_failure: Option<crate::PresentationFailure>,
    pub last_raster_failure: Option<genet_render_host::RasterizeFailure>,
    pub(crate) detached_generation: Option<u64>,
    pub needs_recovery_surface: bool,
    pub runner: Option<T>,
    pub layout: Option<OwnedLayout>,
    pub layout_size: (f32, f32),
    pub(crate) user_zoom: f32,
    pub(crate) fit_factor: f32,
    pub(crate) surface_size: Option<(f32, f32)>,
    pub(crate) last_layout_update_us: u64,
    pub(crate) last_layout_tick_us: u64,
    pub(crate) last_layout_apply_us: u64,
    pub(crate) last_layout_rebuild_us: u64,
    pub(crate) last_style_resolve_us: u64,
    pub(crate) last_layout_with_text_us: u64,
    pub(crate) last_content_extent_us: u64,
    pub(crate) last_layout_mutations: u64,
    pub(crate) last_layout_work: RelayoutWork,
    pub(crate) interaction_layouts: usize,
    pub(crate) interaction_fragments: usize,
    pub(crate) last_layout_rebuilt: bool,
    pub(crate) last_layout_retained: bool,
    pub(crate) last_restyled_elements: usize,
    pub(crate) last_leaf_boxes_us: u64,
    pub(crate) last_leaf_render_us: u64,
    pub(crate) last_leaf_repaints: u64,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) pending_native: Option<crate::presentation::native::PendingFrame>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) native_waiter: Option<genet_render_host::NativeFrameWaiter>,
    pub(crate) raster_cache: crate::presentation::wgpu::RasterCache,
    pub shared: AppShared,
    pub(crate) recovery_subscription: Option<genet_render_host::RecoverySubscription>,
    pub(crate) layout_sheet_generation: u64,
    pub(crate) leaf_keys: Vec<u64>,
    pub(crate) leaf_presence: crate::leaf_presence::LeafPresence,
    pub(crate) button_shapes: crate::button_shapes::ButtonShapes,
    pub cursor: (f32, f32),
    pub pointer_id: i32,
    pub modifiers: Modifiers,
    pub(crate) pressed: Option<crate::input::Pressed>,
    pub(crate) text_drag: Option<crate::input::TextDrag>,
    pub(crate) text_goal: Option<crate::input::TextGoal>,
    pub(crate) composing: Option<crate::input::Composing>,
    pub(crate) text_input: Option<(NodeId, crate::TextPurpose)>,
    pub last_hover: Option<u64>,
    pub last_focus: Option<u64>,
    pub(crate) last_pressed: Option<NodeId>,
    pub(crate) placed_layers: std::collections::HashMap<NodeId, crate::frame::Placed>,
    pub(crate) last_focus_shows: bool,
    /// The keyboard is with another window, or with something else on the page.
    pub(crate) away: bool,
    pub last_hover_hit: Option<NodeId>,
    pub(crate) pointer: crate::input::PointerPlace,
    /// What the runner was told that the pointer is on, and the layout in which that was looked up.
    pub(crate) rests_on: Option<NodeId>,
    pub(crate) rests_in: Option<crate::SemanticStamp>,
    pub(crate) wakes: Vec<(crate::Instant, u64)>,
    pub anim_base: crate::Instant,
    pub(crate) history: cambium::history::History,
    /// The record of what is being answered now.
    pub(crate) draft: Option<crate::input::Draft>,
    /// Where what is done now comes from, if not from where it seems to.
    pub(crate) route: Option<cambium::history::Route>,
    pub a11y: Option<Box<dyn Accessibility>>,
    pub a11y_publication_observer: Option<Box<dyn FnMut(crate::A11yPublicationSnapshot)>>,
    pub(crate) a11y_publication: crate::A11yPublication,
    pub(crate) a11y_publication_sequence: u64,
    pub(crate) a11y_published_inputs: Option<crate::frame::A11yInputs>,
    pub(crate) a11y_moving: Option<(crate::Instant, Option<NodeId>)>,
    pub(crate) a11y_unasked: bool,
    pub(crate) next_frame_requested: bool,
    pub(crate) a11y_retained: Option<crate::frame::RetainedPublication>,
    pub(crate) a11y_admission: Option<crate::frame::Admission>,
    pub(crate) menu_taken: bool,
    pub(crate) leaf_gesture: Option<cambium::LeafGesture>,
    pub(crate) a11y_wake: Arc<AtomicBool>,
    pub files: Option<Box<dyn crate::FileChooser>>,
    pub(crate) file_answers: crate::files::FileAnswers,
    pub hidden: bool,
    pub commands: WindowCommands,
    pub geometry: Option<WindowGeometry>,
    pub wake_pending: Arc<AtomicBool>,
    pub scrollbar_fade: ScrollbarFade<ScrollTarget>,
    pub(crate) scrollbar_drag: Option<crate::input::ScrollbarDrag>,
    pub(crate) hovered_scroll_targets: Vec<ScrollTarget>,
    pub(crate) touch: crate::input::TouchState,
    pub(crate) system_preferences: Preferences,
    pub(crate) preferences: Preferences,
    /// What each hook was last given, `frame` first.
    pub(crate) heard: [Looks; 4],
    pub(crate) preferences_stale: Arc<AtomicBool>,
    pub close_requested: bool,
    pub pending_sheet: Option<String>,
    pub pending_ui_zoom: Option<f32>,
    pub pending_preferences: Option<PreferenceChoices>,
    pub pending_capture: Option<CaptureFn>,
    pub capture_owner: crate::CaptureOwner,
    pub pending_presentation_observer: Option<PresentationObserver<State, Logic, V, T>>,
    pub pending_stamped_capture: Option<StampedCaptureFn>,
    pub presentation_host: u64,
    pub presentation_sequence: u64,
    pub(crate) native_receiving: bool,
    pub(crate) displayed_input: Option<Rc<crate::owned_layout::PresentedInput>>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) frozen_dom: crate::owned_layout::FrozenDomCapture,
    pub(crate) displayed_presentation: Option<PresentedFrame>,
    pub(crate) native_completion_pending: Arc<AtomicBool>,
    pub(crate) native_dirty: bool,
    pub last_redraw_presentation: Option<PresentedFrame>,
    pub pending_paint_capture: Option<PaintCaptureFn>,
    pub pending_pointer: Vec<HostPointer>,
    pub(crate) pending_a11y: Vec<crate::QueuedA11y>,
    pub(crate) pending_checks: Vec<crate::conformance::QueuedCheck>,
    pub(crate) a11y_owner: Rc<std::cell::Cell<bool>>,
    draining_a11y: bool,
    pub pending_scroll: Vec<ScrollRequest>,
    pub caret_followed: Option<(NodeId, usize)>,
    pub last_frame_profile: Option<FrameProfile>,
    pub tab_held: bool,
}

pub struct Host<State: 'static, Logic, V, T = Runner<State, Logic, V>>
where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    pub options: HostOptions,
    pub init: Option<InitFn<State, Logic>>,
    pub hooks: HostHooks<State, Logic, V, T>,
    pub s: HostState<State, Logic, V, T>,
    pub wake: HostWake,
}

#[derive(Clone, Copy)]
pub enum Hook {
    AfterDispatch,
    AfterFrame,
    AfterWake,
}

#[cfg(test)]
#[path = "host/disposal_controls.rs"]
mod disposal_controls;

#[path = "host/viewport.rs"]
mod viewport;

#[path = "host/options.rs"]
mod options;

pub use options::{AppFrameInsets, HostOptions, VectorImageSource, WindowFrame};

#[path = "host/capture_types.rs"]
mod capture_types;

pub use capture_types::{
    CaptureFn, CaptureFrame, CaptureRefusal, PaintCaptureFn, PresentationObserver, PresentedFrame,
    StampedCaptureFn, StampedCaptureFrame,
};

#[path = "host/events.rs"]
mod events;

pub use events::{
    CloseDisposition, CloseRequest, FrameProfile, HostPointer, IdlePolicy, RelayoutCause,
    RelayoutProfile, RelayoutWork, ScrollIntoView, ScrollRequest, WheelUnit,
};

#[path = "host/context.rs"]
mod context;

pub(crate) use context::{Looks, News};

#[path = "host/preferences.rs"]
mod preferences;

pub use cambium::preferences::{
    AppPreferences, Contrast, Motion, PreferenceChoices, Preferences, Scheme,
};
pub(crate) use preferences::device_with;

#[path = "host/state_ops.rs"]
mod state_ops;

#[path = "host/startup.rs"]
mod startup;

#[path = "host/commands.rs"]
mod commands;

#[path = "host/hooks.rs"]
mod hooks;

#[path = "host/presentation_hooks.rs"]
mod presentation_hooks;

pub use hooks::{
    AppHook, CloseRequestHook, FocusedTextHook, FrameHook, HostHooks, KeyInterceptHook,
};
