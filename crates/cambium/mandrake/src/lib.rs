use std::path::PathBuf;

use cambium_rootstock::{AppCtx, NodeId, meristem_bounds::RootView};
use taproot::ProbeSnapshot;

mod capture;
mod scenario;
pub use capture::{CaptureBackend, Readback};
pub use capture::{StampedFrame, StampedReadback};
mod pairing;
pub use pairing::{
    CaptureObserver, CapturePairing, CaptureProjection, CaptureProjectionLimits, CaptureRequest,
    Presentation,
};
pub use scenario::{CaptureRecord, LaneConfig};
mod checkpoints;
mod clicks;
pub use clicks::Clicks;
mod command;
mod conform;
pub use command::CommandAuditLimits;
mod cost;
mod lane;
mod operate;
mod pixels;
mod probe;
mod wheel;

pub use checkpoints::{Checkpoint, Checkpoints};
pub use cost::{CostObservation, Costs, Totals};
pub use lane::{Capture, Lane, capture_path};
pub use pixels::{PixelCheck, Viewport, ViewportTransform, create_parent, write_png};

pub type DiagnosticBatch = apparatus_core::Batch<serde_json::Value>;

pub type Ctx<'a, P> =
    AppCtx<'a, <P as Product>::State, <P as Product>::Logic, <P as Product>::View>;

pub trait Product: Sized {
    type State: 'static;
    type Logic: FnMut(&Self::State) -> Self::View + 'static;
    type View: RootView<Self::State>;

    const KIND: &'static str;
    const SURFACE: &'static str;
    const LOG_PREFIX: &'static str;

    fn sheet(&self) -> &str;

    fn snapshot(&self, ctx: &Ctx<'_, Self>, captures: usize, opacity: f32) -> ProbeSnapshot;

    fn capture_observer(&self) -> Option<CaptureObserver<Self>> {
        None
    }

    fn drain_events(&mut self, _ctx: &mut Ctx<'_, Self>) -> Vec<String> {
        Vec::new()
    }

    fn default_capture_path(&self) -> PathBuf {
        PathBuf::from("capture.png")
    }

    fn act(&mut self, ctx: &mut Ctx<'_, Self>, label: &str) -> bool {
        let _ = (ctx, label);
        false
    }

    fn invoke(
        &mut self,
        _ctx: &mut Ctx<'_, Self>,
        _invocation: &cambium::Invocation,
    ) -> Option<cambium::Outcome> {
        Some(cambium::Outcome::Refused {
            reason: "this product does not support command invocation".into(),
        })
    }

    fn busy(&self, ctx: &Ctx<'_, Self>, capture_pending: bool) -> Option<bool> {
        let _ = (ctx, capture_pending);
        None
    }

    fn busy_mut(&mut self, ctx: &mut Ctx<'_, Self>, capture_pending: bool) -> Option<bool> {
        self.busy(ctx, capture_pending)
    }

    fn inspect(&mut self, _name: &str, _frame: &cambium_rootstock::Frame) {}

    fn receipt_checks(&self, _captures: &[CaptureRecord]) -> Vec<String> {
        Vec::new()
    }

    fn receipt_lines(&self) -> Vec<String> {
        Vec::new()
    }

    fn diagnostic_attachment(
        &mut self,
        _ctx: &mut Ctx<'_, Self>,
    ) -> Result<Option<DiagnosticBatch>, String> {
        Ok(None)
    }

    fn complete(
        &mut self,
        _ctx: &mut Ctx<'_, Self>,
        _outcome: &taproot::Outcome,
    ) -> Result<(), String> {
        Ok(())
    }

    fn close_on_completion(&self) -> bool {
        true
    }

    fn viewport(&self, ctx: &Ctx<'_, Self>) -> Option<Viewport> {
        let _ = ctx;
        None
    }

    fn target_point(&self, ctx: &Ctx<'_, Self>, node: NodeId, rect: [f32; 4]) -> (f32, f32) {
        let _ = (ctx, node);
        (rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5)
    }

    fn opacity_sheet(&self, opacity: f32) -> Option<String> {
        let _ = opacity;
        None
    }

    fn cost_observation(&self, ctx: &Ctx<'_, Self>) -> CostObservation {
        let _ = ctx;
        CostObservation::default()
    }

    fn cost_details(&self, ctx: &Ctx<'_, Self>) -> Option<serde_json::Value> {
        let _ = ctx;
        None
    }

    fn app_step(
        &mut self,
        ctx: &mut Ctx<'_, Self>,
        checkpoints: Checkpoints<'_>,
        line: &str,
    ) -> Result<(), String> {
        let _ = (ctx, checkpoints);
        Err(format!("unknown scenario step: {line}"))
    }

    fn app_step_with_clicks(
        &mut self,
        ctx: &mut Ctx<'_, Self>,
        checkpoints: Checkpoints<'_>,
        _clicks: &mut Clicks,
        line: &str,
    ) -> Result<(), String> {
        self.app_step(ctx, checkpoints, line)
    }
}

#[cfg(test)]
mod tests;
