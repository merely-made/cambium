use crate::{Leaf, PaintCx, Size, SizeHint};

pub struct SceneSlot {
    pending: Option<vello::Scene>,
    intrinsic: Size,
    dirty: bool,
}

impl SceneSlot {
    pub fn new(intrinsic: Size) -> Self {
        Self {
            pending: None,
            intrinsic,
            dirty: false,
        }
    }

    pub fn set_scene(&mut self, scene: vello::Scene) {
        self.pending = Some(scene);
        self.dirty = true;
    }
}

impl Leaf for SceneSlot {

    fn measure(&mut self, _known: SizeHint, _available: SizeHint) -> Size {
        self.intrinsic
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if let Some(scene) = self.pending.take() {
            cx.set_scene(scene);
        }
        self.dirty = false;
    }

    fn paint_dirty(&self) -> bool {
        self.dirty
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LeafRegistry, RenderedLeaves};
    use paint_list_api::PaintCmd;

    fn size48() -> Size {
        Size {
            width: 48.0,
            height: 32.0,
        }
    }

    fn a_scene() -> vello::Scene {
        let mut s = vello::Scene::new();
        s.fill(
            vello::peniko::Fill::NonZero,
            vello::kurbo::Affine::IDENTITY,
            vello::peniko::Color::from_rgb8(200, 40, 40),
            None,
            &vello::kurbo::Rect::new(0.0, 0.0, 10.0, 10.0),
        );
        s
    }

    #[test]
    fn scene_slot_splices_external_texture_and_gates_epochs() {
        let mut reg: LeafRegistry<u64> = LeafRegistry::new();
        reg.insert(77, Box::new(SceneSlot::new(size48())));
        let mut out = RenderedLeaves::new();
        let sized = |_k: u64| Some(size48());

        assert_eq!(reg.render_into(sized, &mut out), 1);
        assert!(out.get(77).unwrap().is_empty());
        assert!(
            out.scenes().next().is_none(),
            "no scene until one is pushed"
        );
        assert_eq!(reg.render_into(sized, &mut out), 0, "then stable");

        reg.get_mut_as::<SceneSlot>(&77)
            .unwrap()
            .set_scene(a_scene());
        assert_eq!(reg.render_into(sized, &mut out), 1);
        let splice = out.get(77).expect("spliced");
        assert_eq!(splice.len(), 1);
        assert!(matches!(
            &splice[0],
            PaintCmd::DrawExternalTexture(et)
                if et.texture_key == 77
                    && (et.placement.bounds.max.x - 48.0).abs() < 0.01
        ));
        let (key, _scene, epoch, size) = out.scenes().next().expect("scene awaiting rasterize");
        assert_eq!(key, 77);
        let first_epoch = epoch;
        assert_eq!(size, size48());

        assert_eq!(reg.render_into(sized, &mut out), 0);
        assert_eq!(out.scenes().next().unwrap().2, first_epoch, "epoch stable");

        reg.get_mut_as::<SceneSlot>(&77)
            .unwrap()
            .set_scene(a_scene());
        assert_eq!(reg.render_into(sized, &mut out), 1);
        let next_epoch = out.scenes().next().unwrap().2;
        assert!(next_epoch > first_epoch, "epoch moved");

        let bigger = |_k: u64| {
            Some(Size {
                width: 64.0,
                height: 40.0,
            })
        };
        assert_eq!(reg.render_into(bigger, &mut out), 1);
        let (_, scene, epoch, size) = out.scenes().next().unwrap();
        assert!(epoch > next_epoch);
        assert_eq!(size.width, 64.0);
        assert!(!scene.encoding().is_empty(), "prior scene carried forward");
        let splice = out.get(77).unwrap();
        assert!(matches!(
            &splice[0],
            PaintCmd::DrawExternalTexture(et)
                if (et.placement.bounds.max.x - 64.0).abs() < 0.01
        ));
    }
}
