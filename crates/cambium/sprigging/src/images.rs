use paint_list_api::{IdNamespace, ImageItem, ImageKey, ImageResource, PaintCmd};

use crate::{PaintCx, RenderedLeaves};

// Genet assigns document images in namespace zero. Rebase a leaf's local
// indices at splice time, only when its commands actually enter this frame.
const LEAF: IdNamespace = IdNamespace(1);

impl PaintCx<'_> {
    pub fn draw_image(&mut self, mut item: ImageItem, mut pixels: ImageResource) -> bool {
        let len = u64::from(pixels.width) * u64::from(pixels.height);
        if len == 0 || len.checked_mul(4) != Some(pixels.data.len() as u64) {
            return false;
        }
        let key = ImageKey(
            LEAF,
            self.images.len().try_into().expect("too many leaf images"),
        );
        item.image_key = key;
        pixels.key = key;
        self.images.push(pixels);
        self.emit(PaintCmd::DrawImage(item));
        true
    }

    pub fn images(&self) -> &[ImageResource] {
        &self.images
    }
}

impl RenderedLeaves {
    pub fn images(&self, key: u64) -> &[ImageResource] {
        self.map
            .get(&key)
            .filter(|leaf| !leaf.splice.is_empty())
            .map_or(&[], |leaf| &leaf.images)
    }

    pub fn commands_with_images(
        &self,
        key: u64,
        images: &mut Vec<ImageResource>,
    ) -> Option<Vec<PaintCmd>> {
        let mut commands = self.get(key)?.to_vec();
        let local = self.images(key);
        let start = images.len();
        for command in &mut commands {
            if let PaintCmd::DrawImage(item) = command
                && item.image_key.0 == LEAF
            {
                let Some(pixels) = local.get(item.image_key.1 as usize) else {
                    images.truncate(start);
                    return None;
                };
                let mut resource = pixels.clone();
                resource.key = ImageKey(
                    LEAF,
                    images.len().try_into().expect("too many frame images"),
                );
                item.image_key = resource.key;
                images.push(resource);
            }
        }
        Some(commands)
    }
}
