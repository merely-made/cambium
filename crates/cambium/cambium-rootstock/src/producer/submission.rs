use super::ProducerContext;

impl ProducerContext<'_> {
    pub fn try_rasterize_scaled_for(
        &self,
        surface: u64,
        scene: &netrender::Scene,
        width: u32,
        height: u32,
        clear: netrender::ColorLoad,
        scale: f32,
    ) -> Result<(wgpu::Texture, wgpu::TextureView), genet_render_host::RasterizeFailure> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(submission) = self.native_submission {
            return submission.rasterize(surface, scene, width, height, clear, scale);
        }
        self.core
            .try_rasterize_scaled_for(surface, scene, width, height, clear, scale)
    }
}
