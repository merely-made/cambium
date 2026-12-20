use crate::{
    DropTarget, Edge, Tile, TileEvent, TileId, TileTree, WorkbenchEffect, WorkbenchOutcome,
};

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RelativeRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FloatSizeConstraints {
    pub min_width: f32,
    pub min_height: f32,
    pub max_width: Option<f32>,
    pub max_height: Option<f32>,
}

impl Default for FloatSizeConstraints {
    fn default() -> Self {
        Self {
            min_width: 0.0,
            min_height: 0.0,
            max_width: None,
            max_height: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FloatingTile {
    pub tile: Tile,
    pub rect: RelativeRect,
    #[cfg_attr(feature = "serde", serde(default))]
    pub constraints: FloatSizeConstraints,
    pub z: u32,
    pub pinned: bool,
    pub visible: bool,
}

impl FloatingTile {
    pub fn resolve(&self, area: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
        let (ax, ay, aw, ah) = area;
        let c = &self.constraints;
        let width = constrained_extent(aw, self.rect.width, c.min_width, c.max_width);
        let height = constrained_extent(ah, self.rect.height, c.min_height, c.max_height);
        let x = (ax + finite(self.rect.x) * aw).clamp(ax, (ax + aw - width).max(ax));
        let y = (ay + finite(self.rect.y) * ah).clamp(ay, (ay + ah - height).max(ay));
        (x, y, width, height)
    }
}

fn constrained_extent(available: f32, proportion: f32, min: f32, max: Option<f32>) -> f32 {
    let available = available.max(0.0);
    let min = finite(min).max(0.0).min(available);
    let max = max.map(finite).unwrap_or(available).max(min).min(available);
    (available * finite(proportion).max(0.0)).clamp(min, max)
}

fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FloatDockTarget {
    TiledRoot,
    Beside { target: TileId, edge: Edge },
    Tab { target: TileId },
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FloatEvent {
    Float {
        tile: TileId,
        rect: RelativeRect,
    },
    Dock {
        tile: TileId,
        target: FloatDockTarget,
    },
    Raise(TileId),
    SetRect {
        tile: TileId,
        rect: RelativeRect,
    },
    SetConstraints {
        tile: TileId,
        constraints: FloatSizeConstraints,
    },
    SetPinned {
        tile: TileId,
        pinned: bool,
    },
    SetVisible {
        tile: TileId,
        visible: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum WorkspaceEvent {
    Tile(TileEvent),
    Float(FloatEvent),
}

impl From<TileEvent> for WorkspaceEvent {
    fn from(event: TileEvent) -> Self {
        Self::Tile(event)
    }
}

impl From<FloatEvent> for WorkspaceEvent {
    fn from(event: FloatEvent) -> Self {
        Self::Float(event)
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Workspace {
    tiled: TileTree,
    floating: Vec<FloatingTile>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new(TileTree::empty())
    }
}

impl Workspace {
    pub fn new(tiled: TileTree) -> Self {
        Self {
            tiled,
            floating: Vec::new(),
        }
    }

    pub fn tiled(&self) -> &TileTree {
        &self.tiled
    }

    pub fn tiled_mut(&mut self) -> &mut TileTree {
        &mut self.tiled
    }

    pub fn floating(&self) -> &[FloatingTile] {
        &self.floating
    }

    pub fn visible_floating(&self, layer_visible: bool) -> Vec<&FloatingTile> {
        let mut floats: Vec<_> = self
            .floating
            .iter()
            .filter(|f| f.visible && (layer_visible || f.pinned))
            .collect();
        floats.sort_by_key(|f| (f.z, f.tile.id.0));
        floats
    }

    pub fn contains(&self, id: TileId) -> bool {
        self.tiled.find(id).is_some() || self.floating.iter().any(|f| f.tile.id == id)
    }

    pub fn find(&self, id: TileId) -> Option<&Tile> {
        self.tiled.find(id).or_else(|| {
            self.floating
                .iter()
                .find(|f| f.tile.id == id)
                .map(|f| &f.tile)
        })
    }

    pub fn tile_mut(&mut self,id:TileId)->Option<&mut Tile> {
        if self.tiled.find(id).is_some() {self.tiled.tile_mut(id)}
        else {self.floating.iter_mut().find(|float|float.tile.id==id).map(|float|&mut float.tile)}
    }

    pub fn tiles(&self) -> Vec<&Tile> {
        let mut out = self.tiled.tiles();
        out.extend(self.floating.iter().map(|f| &f.tile));
        out
    }

    pub fn apply(&mut self, event: &WorkspaceEvent) -> WorkbenchOutcome {
        let changed = match event {
            WorkspaceEvent::Tile(TileEvent::Dragged {
                tile,
                to: DropTarget::Outside,
            }) => {
                return if self.contains(*tile) {
                    WorkbenchOutcome::Effect(WorkbenchEffect::TearOut { tile: *tile })
                } else {
                    WorkbenchOutcome::Unchanged
                };
            },
            WorkspaceEvent::Tile(TileEvent::Closed(id)) if self.is_floating(*id) => {
                self.floating.retain(|f| f.tile.id != *id);
                true
            },
            WorkspaceEvent::Tile(TileEvent::Activated(id)) if self.is_floating(*id) => {
                self.raise(*id)
            },
            WorkspaceEvent::Tile(event) => self.tiled.apply(event),
            WorkspaceEvent::Float(event) => self.apply_float(*event),
        };
        if changed {
            WorkbenchOutcome::Applied
        } else {
            WorkbenchOutcome::Unchanged
        }
    }

    fn is_floating(&self, id: TileId) -> bool {
        self.floating.iter().any(|f| f.tile.id == id)
    }

    fn apply_float(&mut self, event: FloatEvent) -> bool {
        match event {
            FloatEvent::Float { tile, rect } => self.float(tile, rect),
            FloatEvent::Dock { tile, target } => self.dock(tile, target),
            FloatEvent::Raise(tile) => self.raise(tile),
            FloatEvent::SetRect { tile, rect } => self.with_float(tile, |f| f.rect = rect),
            FloatEvent::SetConstraints { tile, constraints } => {
                self.with_float(tile, |f| f.constraints = constraints)
            },
            FloatEvent::SetPinned { tile, pinned } => self.with_float(tile, |f| f.pinned = pinned),
            FloatEvent::SetVisible { tile, visible } => {
                self.with_float(tile, |f| f.visible = visible)
            },
        }
    }

    fn with_float(&mut self, id: TileId, edit: impl FnOnce(&mut FloatingTile)) -> bool {
        match self.floating.iter_mut().find(|f| f.tile.id == id) {
            Some(float) => {
                edit(float);
                true
            },
            None => false,
        }
    }

    fn float(&mut self, id: TileId, rect: RelativeRect) -> bool {
        let (tile, prior) = if let Some(i) = self.floating.iter().position(|f| f.tile.id == id) {
            let prior = self.floating.remove(i);
            (prior.tile.clone(), Some(prior))
        } else if let Some(tile) = self.tiled.take_tile(id) {
            (tile, None)
        } else {
            return false;
        };
        let z = self.top_z() + 1;
        self.floating.push(FloatingTile {
            tile,
            rect,
            constraints: prior.as_ref().map(|p| p.constraints).unwrap_or_default(),
            z,
            pinned: prior.as_ref().is_some_and(|p| p.pinned),
            visible: prior.as_ref().is_none_or(|p| p.visible),
        });
        true
    }

    fn dock(&mut self, id: TileId, target: FloatDockTarget) -> bool {
        let Some(i) = self.floating.iter().position(|f| f.tile.id == id) else {
            return false;
        };
        let tile = self.floating[i].tile.clone();
        let docked = match target {
            FloatDockTarget::TiledRoot => {
                if !self.tiled.is_empty() {
                    return false;
                }
                self.tiled = TileTree::single(tile);
                true
            },
            FloatDockTarget::Beside { target, edge } => self.tiled.split_beside(target, edge, tile),
            FloatDockTarget::Tab { target } => self.tiled.insert_tab_after(target, tile),
        };
        if docked {
            self.floating.remove(i);
        }
        docked
    }

    fn raise(&mut self, id: TileId) -> bool {
        if !self.is_floating(id) {
            return false;
        }
        self.normalize_z();
        let top = self.floating.len() as u32 + 1;
        self.with_float(id, |f| f.z = top);
        self.normalize_z();
        true
    }

    fn top_z(&self) -> u32 {
        self.floating.iter().map(|f| f.z).max().unwrap_or(0)
    }

    fn normalize_z(&mut self) {
        self.floating.sort_by_key(|f| (f.z, f.tile.id.0));
        for (index, float) in self.floating.iter_mut().enumerate() {
            float.z = index as u32 + 1;
        }
    }

    pub fn take_floating(&mut self, id: TileId) -> Option<FloatingTile> {
        let i = self.floating.iter().position(|f| f.tile.id == id)?;
        Some(self.floating.remove(i))
    }

    pub fn take_tile(&mut self, id: TileId) -> Option<Tile> {
        if let Some(float) = self.take_floating(id) {
            return Some(float.tile);
        }
        self.tiled.take_tile(id)
    }

    pub fn insert_floating(&mut self, mut float: FloatingTile) -> bool {
        if self.contains(float.tile.id) {
            return false;
        }
        float.z = self.top_z() + 1;
        self.floating.push(float);
        true
    }

    pub fn insert_tile_floating(&mut self, tile: Tile, rect: RelativeRect) -> bool {
        self.insert_floating(FloatingTile {
            tile,
            rect,
            constraints: FloatSizeConstraints::default(),
            z: 0,
            pinned: false,
            visible: true,
        })
    }
}

#[cfg(test)]
mod tests;
