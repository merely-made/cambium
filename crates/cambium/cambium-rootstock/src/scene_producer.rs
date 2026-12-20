use std::{
    cell::RefCell,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use crate::{
    PortableProducerError, ProducedScene, ProducedTexture, ProducerContext, ProducerFrameInfo,
    ProducerSemantics, SourceAlpha, SourceEncoding, TextureProducer,
};
use netrender::{ColorLoad, Scene};

static NEXT_SOURCE_IDENTITY: AtomicU64 = AtomicU64::new(1);

fn source_identity() -> u64 {
    NEXT_SOURCE_IDENTITY
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
            value.checked_add(1)
        })
        .expect("scene producer source identity exhausted")
}

pub struct SceneProducer<T> {
    source: Rc<RefCell<T>>,
    source_identity: u64,
    raster_key: u64,
    frame_callback: FrameCallback<T>,
    revision_callback: fn(&T) -> u64,
    semantics_callback: fn(&T) -> Option<ProducerSemantics>,
    texture: Option<wgpu::Texture>,
    physical_size: [u32; 2],
    logical_size: (u32, u32),
    layout_scale: f32,
    revision: u64,
    generation: u64,
}

enum FrameCallback<T> {
    Infallible(fn(&mut T, u32, u32) -> Scene),
    Checked(fn(&mut T, u32, u32) -> Result<Scene, String>),
}

impl<T> SceneProducer<T> {
    pub fn new(
        source: Rc<RefCell<T>>,
        raster_key: u64,
        frame: fn(&mut T, u32, u32) -> Scene,
        revision: fn(&T) -> u64,
        semantics: fn(&T) -> Option<ProducerSemantics>,
    ) -> Self {
        Self::with_callback(
            source,
            raster_key,
            FrameCallback::Infallible(frame),
            revision,
            semantics,
        )
    }

    fn with_callback(
        source: Rc<RefCell<T>>,
        raster_key: u64,
        frame_callback: FrameCallback<T>,
        revision: fn(&T) -> u64,
        semantics: fn(&T) -> Option<ProducerSemantics>,
    ) -> Self {
        Self {
            source,
            source_identity: source_identity(),
            raster_key,
            frame_callback,
            revision_callback: revision,
            semantics_callback: semantics,
            texture: None,
            physical_size: [0, 0],
            logical_size: (0, 0),
            layout_scale: 0.0,
            revision: 0,
            generation: 0,
        }
    }

    pub fn new_checked(
        source: Rc<RefCell<T>>,
        raster_key: u64,
        frame: fn(&mut T, u32, u32) -> Result<Scene, String>,
        revision: fn(&T) -> u64,
        semantics: fn(&T) -> Option<ProducerSemantics>,
    ) -> Self {
        Self::with_callback(
            source,
            raster_key,
            FrameCallback::Checked(frame),
            revision,
            semantics,
        )
    }

    pub fn set_source(&mut self, source: Rc<RefCell<T>>) -> bool {
        if Rc::ptr_eq(&self.source, &source) {
            return false;
        }
        self.source = source;
        self.source_identity = source_identity();
        self.revision = 0;
        self.texture = None;
        true
    }

    fn source_revision(&self) -> u64 {
        (self.revision_callback)(&self.source.borrow())
    }

    fn scene(&mut self, width: u32, height: u32) -> Result<Scene, String> {
        let mut source = self.source.borrow_mut();
        match &self.frame_callback {
            FrameCallback::Infallible(frame) => Ok(frame(&mut source, width, height)),
            FrameCallback::Checked(frame) => frame(&mut source, width, height),
        }
    }
}

impl<T> TextureProducer for SceneProducer<T> {
    fn portable_scene(
        &mut self,
        frame: &ProducerFrameInfo,
    ) -> Result<ProducedScene, PortableProducerError> {
        let width = frame.logical_size.0.round().max(1.0) as u32;
        let height = frame.logical_size.1.round().max(1.0) as u32;
        let scene = self
            .scene(width, height)
            .map_err(|_| PortableProducerError::InvalidSource)?;
        Ok(ProducedScene {
            scene,
            source_identity: self.source_identity,
            source_revision: self.source_revision(),
            alpha: SourceAlpha::Straight,
            encoding: SourceEncoding::Srgb,
        })
    }

    fn render(&mut self, cx: &ProducerContext<'_>) -> Option<ProducedTexture> {
        self.render_checked(cx).ok().flatten()
    }

    fn render_checked(
        &mut self,
        cx: &ProducerContext<'_>,
    ) -> Result<Option<ProducedTexture>, genet_render_host::RasterizeFailure> {
        let logical_size = (
            cx.frame.logical_size.0.round().max(1.0) as u32,
            cx.frame.logical_size.1.round().max(1.0) as u32,
        );
        if !cx.frame.needs_frame
            && self.texture.is_some()
            && self.revision == self.source_revision()
            && self.physical_size == cx.frame.physical_size
            && self.logical_size == logical_size
            && self.layout_scale == cx.frame.layout_scale
        {
            return Ok(None);
        }
        let scene = self
            .scene(logical_size.0, logical_size.1)
            .map_err(genet_render_host::RasterizeFailure::SourceError)?;
        let [width, height] = cx.frame.physical_size;
        let (texture, view) = cx.try_rasterize_scaled_for(
            self.raster_key,
            &scene,
            width,
            height,
            ColorLoad::Clear(wgpu::Color::TRANSPARENT),
            cx.frame.layout_scale,
        )?;
        self.texture = Some(texture);
        self.physical_size = cx.frame.physical_size;
        self.logical_size = logical_size;
        self.layout_scale = cx.frame.layout_scale;
        self.revision = self.source_revision();
        self.generation = self
            .generation
            .checked_add(1)
            .expect("scene producer generation exhausted");
        Ok(Some(ProducedTexture {
            view,
            generation: self.generation,
            alpha: SourceAlpha::Straight,
            encoding: SourceEncoding::Srgb,
        }))
    }

    fn suspend(&mut self) {
        self.texture = None;
    }

    fn semantics(&self) -> Option<ProducerSemantics> {
        (self.semantics_callback)(&self.source.borrow())
    }
}

#[cfg(test)]
mod tests {
    use crate::ProducerRole;

    use super::*;

    struct Source {
        name: String,
        revision: u64,
        frames: Vec<(u32, u32)>,
    }

    fn source(name: &str) -> Rc<RefCell<Source>> {
        Rc::new(RefCell::new(Source {
            name: name.to_owned(),
            revision: 7,
            frames: Vec::new(),
        }))
    }

    fn frame(source: &mut Source, width: u32, height: u32) -> Scene {
        source.frames.push((width, height));
        Scene::new(width, height)
    }

    fn revision(source: &Source) -> u64 {
        source.revision
    }

    fn semantics(source: &Source) -> Option<ProducerSemantics> {
        Some(ProducerSemantics {
            role: Some(ProducerRole::Image),
            name: Some(source.name.clone()),
            children: Vec::new(),
        })
    }

    #[test]
    fn arbitrary_mutable_source_callbacks_do_not_claim_transactional_staging() {
        let producer = SceneProducer::new(source("source"), 83, frame, revision, semantics);
        assert!(!producer.supports_native_staging());
    }

    #[test]
    fn rebinding_redirects_all_callbacks_even_when_revisions_coincide() {
        let original = source("Original document");
        let replacement = source("Reopened document");
        let mut producer = SceneProducer::new(original.clone(), 81, frame, revision, semantics);
        producer.scene(320, 240);
        producer.revision = producer.source_revision();
        producer.generation = 11;

        assert!(!producer.set_source(original.clone()));
        assert_eq!(producer.revision, 7);
        assert_eq!(producer.generation, 11);
        assert!(producer.set_source(replacement.clone()));
        assert_eq!(
            producer.revision, 0,
            "matching revisions must not preserve old source output"
        );
        assert_eq!(
            producer.generation, 11,
            "output generations remain monotonic across rebinds"
        );
        assert_eq!(producer.source_revision(), 7);
        assert_eq!(
            producer.semantics().unwrap().name.as_deref(),
            Some("Reopened document")
        );
        producer.scene(640, 480);
        assert_eq!(original.borrow().frames, [(320, 240)]);
        assert_eq!(replacement.borrow().frames, [(640, 480)]);

        replacement.borrow_mut().revision = 8;
        replacement.borrow_mut().name = "Updated document".into();
        assert_eq!(producer.source_revision(), 8);
        assert_eq!(
            producer.semantics().unwrap().name.as_deref(),
            Some("Updated document")
        );
    }

    #[test]
    fn an_absent_semantic_projection_keeps_the_host_dom_semantics() {
        let mut producer =
            SceneProducer::new(source("DOM owns the name"), 82, frame, revision, |_| None);
        assert_eq!(producer.semantics(), None);
    }
}
