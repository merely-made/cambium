// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Browser draws share the Workshop's RenderCore. A raw Classic draw leaves
//! quality observations that the next native submission cannot attribute.
//! Complete each checked draw before offering its view to the compositor.

use super::{ColorLoad, RenderCore, Scene, WorkspaceRect, physical_extent};
use pelt_core::PeltTileFrame;

type Layers = (wgpu::TextureView, Vec<(wgpu::TextureView, WorkspaceRect)>);

// Reserve the upper half of the cache keys for Pelt. Key by visible slot,
// not document identity: opening new documents must not grow GPU caches.
const CHROME: u64 = 1 << 63;

pub(super) fn chrome(
    core: &RenderCore,
    scene: &Scene,
    width: u32,
    height: u32,
    scale: f32,
) -> Result<wgpu::TextureView, String> {
    core.try_rasterize_scaled_for(
        CHROME,
        scene,
        width,
        height,
        ColorLoad::Clear(wgpu::Color {
            r: 0.10,
            g: 0.10,
            b: 0.12,
            a: 1.0,
        }),
        scale,
    )
    .map(|(_, view)| view)
    .map_err(|error| format!("Pelt chrome rasterization failed: {error}"))
}

pub(super) fn layers(
    core: &RenderCore,
    scene: &Scene,
    tiles: &[PeltTileFrame<Scene>],
    width: u32,
    height: u32,
    scale: f32,
) -> Result<Layers, String> {
    let pane = chrome(core, scene, width, height, scale)?;
    let mut layers = Vec::with_capacity(tiles.len());
    for (slot, layer) in tiles.iter().enumerate() {
        let (_, view) = core
            .try_rasterize_scaled_for(
                CHROME + 1 + slot as u64,
                &layer.frame,
                physical_extent(layer.rect.width, scale),
                physical_extent(layer.rect.height, scale),
                ColorLoad::Clear(wgpu::Color::WHITE),
                scale,
            )
            .map_err(|error| format!("Pelt tile {} rasterization failed: {error}", layer.tile.0))?;
        layers.push((view, layer.rect));
    }
    Ok((pane, layers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace_viewer::TileId;
    use netrender::NetrenderOptions;
    use std::sync::Arc;

    #[test]
    #[ignore = "requires a native wgpu adapter"]
    fn browser_chrome_and_tile_leave_the_shared_core_ready_for_workshop() {
        let core = Arc::new(
            RenderCore::boot(NetrenderOptions {
                enable_vello: true,
                tile_cache_size: Some(64),
                ..Default::default()
            })
            .unwrap(),
        );
        let scene = || {
            let mut scene = Scene::new(64, 48);
            scene.push_rect(1., 2., 30., 20., [0.25, 0.5, 0.75, 1.]);
            scene
        };
        let tile = PeltTileFrame {
            tile: TileId(1),
            rect: WorkspaceRect::new(0., 0., 64., 48.),
            frame: scene(),
        };
        let (_, tiles) = layers(&core, &scene(), &[tile], 64, 48, 1.).unwrap();
        assert_eq!(tiles.len(), 1);
        assert_eq!(core.renderer().vello_curve_quality_status(), Some((0, 0)));
        let _workshop = core.try_begin_native_frame().expect("Workshop admission");
    }
}
