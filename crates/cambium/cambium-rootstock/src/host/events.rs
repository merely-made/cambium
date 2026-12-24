use super::*;
use layout_dom_api::DomMutation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseRequest {
    Native,
    Command,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseDisposition {
    KeepVisible,
    Hide,
    Exit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RelayoutCause {
    #[default]
    Unchanged,
    NewSession,
    Stylesheet,
    Viewport,
    Titlebar,
    Structure,
    Attribute,
    Text,
    ControlState,
}

impl RelayoutCause {
    pub(crate) fn from_mutations(mutations: &[DomMutation<NodeId>]) -> (Self, Option<NodeId>) {
        let mut first = (Self::Unchanged, None);
        for mutation in mutations {
            let (cause, node) = match *mutation {
                DomMutation::Inserted { node, .. }
                | DomMutation::Removed { node, .. }
                | DomMutation::SubtreeReplaced { node }
                | DomMutation::Moved { node, .. } => return (Self::Structure, Some(node)),
                DomMutation::AttributeChanged { node, .. } => (Self::Attribute, node),
                DomMutation::CharacterDataChanged { node } => (Self::Text, node),
                DomMutation::FormControlStateChanged { node }
                | DomMutation::FormControlInteractionStateChanged { node }
                | DomMutation::OptionStateChanged { node }
                | DomMutation::FormControlCustomValidityChanged { node } => {
                    (Self::ControlState, node)
                },
            };
            if first.1.is_none() {
                first = (cause, Some(node));
            }
        }
        first
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RelayoutWork {
    pub cause: RelayoutCause,
    pub cause_node: Option<NodeId>,
    pub borrowed: genet_livery::BorrowedLayoutWork,
    pub full_fragments: usize,
    pub leaf_geometry_node_visits: usize,
    pub interaction_layouts: usize,
    pub interaction_fragments: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RelayoutProfile {
    pub layout_update_us: u64,
    pub layout_tick_us: u64,
    pub layout_apply_us: u64,
    pub layout_rebuild_us: u64,
    pub style_resolve_us: u64,
    pub layout_with_text_us: u64,
    pub content_extent_us: u64,
    pub layout_mutations: u64,
    pub layout_work: RelayoutWork,
    pub layout_rebuilt: bool,
    pub leaf_boxes_us: u64,
    pub leaf_render_us: u64,
    pub leaf_repaints: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameProfile {
    pub input_dom_nodes_copied: usize,
    pub input_dom_nodes_removed: usize,
    pub input_full_plane_copies: usize,
    pub input_plane_refresh_fragments: usize,
    pub input_plane_batch_replayed: bool,
    pub input_plane_refresh_us: u64,
    pub native_work: crate::NativeWorkAttribution,
    pub producers: crate::ProducerFrameStats,
    pub total_us: u64,
    pub frame_hook_us: u64,
    pub relayout_us: u64,
    pub layout_update_us: u64,
    pub layout_tick_us: u64,
    pub layout_apply_us: u64,
    pub layout_rebuild_us: u64,
    pub style_resolve_us: u64,
    pub layout_with_text_us: u64,
    pub content_extent_us: u64,
    pub layout_mutations: u64,
    pub layout_work: RelayoutWork,
    pub layout_rebuilt: bool,
    pub layout_retained: bool,
    pub restyled_elements: usize,
    pub leaf_boxes_us: u64,
    pub leaf_render_us: u64,
    pub leaf_repaints: u64,
    pub leaf_fragments_us: u64,
    pub ime_us: u64,
    pub emit_scene_us: u64,
    pub portable_producer_plan_us: u64,
    pub portable_assembly_us: u64,
    pub portable_materialize_us: u64,
    pub portable_materialization_reused: bool,
    pub shadows_us: u64,
    pub raster_us: u64,
    pub raster_reused: bool,
    pub native_pending: bool,
    pub native_submit_us: u64,
    pub native_collect_us: u64,
    pub native_latency_us: u64,
    pub native_timing_available: bool,
    pub native_preseal_us: u64,
    pub native_queue_us: u64,
    pub native_worker_us: u64,
    pub native_ready_to_collect_us: u64,
    pub native_postcollect_us: u64,
    pub native_timeline_us: u64,
    pub acquire_us: u64,
    pub clear_us: u64,
    pub compose_us: u64,
    pub present_us: u64,
    pub capture_us: u64,
    pub pointer_us: u64,
    pub a11y_us: u64,
    pub a11y_publish_us: u64,
    pub a11y_actions_us: u64,
    pub raster_total_us: u64,
    pub tile_invalidate_us: u64,
    pub dirty_tile_rebuild_us: u64,
    pub master_compose_us: u64,
    pub vello_render_us: u64,
    pub dirty_tiles: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HostPointer {
    Moved(f32, f32),
    Press(f32, f32),
    Release(f32, f32),
    SecondaryPress(f32, f32),
    SecondaryRelease(f32, f32),
    Cancel,
    Wheel {
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        unit: WheelUnit,
        modifiers: Modifiers,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WheelUnit {
    #[default]
    Pixels,
    Lines,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollIntoView {
    pub node: NodeId,
    pub align: ScrollAlign,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollRequest {
    IntoView(ScrollIntoView),
    Text {
        node: NodeId,
        byte: usize,
        align: ScrollAlign,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdlePolicy {
    Wait,
    /// Draws at once, and comes back after this long to draw again.
    Animate(std::time::Duration),
    /// Comes back after this long. There is nothing to draw until then.
    WakeAfter(std::time::Duration),
    A11yWake,
}

impl IdlePolicy {
    /// What suits both of two windows that share a loop.
    pub fn sooner(self, other: Self) -> Self {
        match (self, other) {
            (Self::A11yWake, _) | (_, Self::A11yWake) => Self::A11yWake,
            (Self::Animate(a), Self::Animate(b) | Self::WakeAfter(b))
            | (Self::WakeAfter(b), Self::Animate(a)) => Self::Animate(a.min(b)),
            (Self::WakeAfter(a), Self::WakeAfter(b)) => Self::WakeAfter(a.min(b)),
            (Self::Wait, policy) | (policy, Self::Wait) => policy,
        }
    }
}

impl FrameProfile {
    pub fn summary(self) -> String {
        format!(
            "native-pending={} native-submit={}us native-collect={}us native-latency={}us total={}us hook={}us relayout={}us layout-update={}us tick={}us apply={}us layout-rebuild={}us style-resolve={}us layout-text={}us content-extent={}us mutations={} layout-rebuilt={} layout-work={:?} leaf-boxes={}us leaf-render={}us leaf-repaints={} fragments={}us emit={}us raster={}us raster-reused={} acquire={}us clear={}us compose={}us capture={}us present={}us a11y={}us raster-inner={}us invalidate={}us rebuild={}us master={}us vello={}us dirty-tiles={} producer={}us staging={}us producer-calls={} stages={} work=[{}]",
            self.native_pending,
            self.native_submit_us,
            self.native_collect_us,
            self.native_latency_us,
            self.total_us,
            self.frame_hook_us,
            self.relayout_us,
            self.layout_update_us,
            self.layout_tick_us,
            self.layout_apply_us,
            self.layout_rebuild_us,
            self.style_resolve_us,
            self.layout_with_text_us,
            self.content_extent_us,
            self.layout_mutations,
            self.layout_rebuilt,
            self.layout_work,
            self.leaf_boxes_us,
            self.leaf_render_us,
            self.leaf_repaints,
            self.leaf_fragments_us,
            self.emit_scene_us,
            self.raster_us,
            self.raster_reused,
            self.acquire_us,
            self.clear_us,
            self.compose_us,
            self.capture_us,
            self.present_us,
            self.a11y_us,
            self.raster_total_us,
            self.tile_invalidate_us,
            self.dirty_tile_rebuild_us,
            self.master_compose_us,
            self.vello_render_us,
            self.dirty_tiles,
            self.producers.render_us,
            self.producers.stage_us,
            self.producers.render_calls,
            self.producers.stages,
            self.native_work.summary(),
        )
    }
}

impl From<ScrollIntoView> for ScrollRequest {
    fn from(request: ScrollIntoView) -> Self {
        Self::IntoView(request)
    }
}
