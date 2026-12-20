use sceno::{Arrangement, AxisValue, Footprint, Placement, ScoreItem, Size2, Vec2};

mod axial;
mod embedded;
mod lsystem;
pub(crate) mod mosaic;
pub(crate) mod partition;
mod penrose;
mod radial;
pub(crate) mod setscape;
mod stack;
mod table;

pub(crate) fn arrange(arrangement: &Arrangement, items: &[&ScoreItem]) -> Option<Vec<Vec2>> {
    Some(match arrangement {
        Arrangement::Spiral(_)
        | Arrangement::Grid(_)
        | Arrangement::Geographic(_)
        | Arrangement::Hulls(_) => return None,
        Arrangement::Stack(config) => stack::place(config, items),
        Arrangement::Penrose(config) => penrose::place(config, items),
        Arrangement::LSystem(config) => lsystem::place(config, items),
        Arrangement::Timeline(config) => axial::timeline(config, items),
        Arrangement::Kanban(config) => axial::kanban(config, items),
        Arrangement::Embedded(config) => embedded::place(config, items),
        Arrangement::Radial(config) => radial::place(config, items),
        Arrangement::Partition(_)
        | Arrangement::Setscape(_)
        | Arrangement::Mosaic(_)
        | Arrangement::Crystal(_)
        | Arrangement::Table(_) => shape(arrangement, items, None)?.positions,
        Arrangement::Custom { .. } => return None,
    })
}

pub(crate) struct Shape {
    pub positions: Vec<Vec2>,
    pub footprints: Vec<Option<Footprint>>,
    pub regions: Vec<ShapedRegion>,
}

impl Shape {
    fn unplaced(count: usize) -> Self {
        Self {
            positions: vec![Vec2::ZERO; count],
            footprints: vec![None; count],
            regions: Vec::new(),
        }
    }
}

pub(crate) struct ShapedRegion {
    pub contour: Vec<Vec2>,
    pub label: Option<String>,
    pub members: Vec<usize>,
}

pub(crate) fn shape(
    arrangement: &Arrangement,
    items: &[&ScoreItem],
    partition_focus: Option<&str>,
) -> Option<Shape> {
    match arrangement {
        Arrangement::Partition(config) => Some(partition::shape(config, items, partition_focus)),
        Arrangement::Setscape(config) => Some(setscape::shape(config, items)),
        Arrangement::Mosaic(config) => Some(mosaic::shape(config, items)),
        Arrangement::Crystal(config) => {
            let mut shape = Shape::unplaced(items.len());
            let columns = (items.len() as f32).sqrt().ceil().max(1.0) as usize;
            let size = Size2::new(
                config.tile.w.max(config.smallest_side),
                config.tile.h.max(config.smallest_side),
            );
            let gap = config.spacing.max(crate::crystal::CLEARANCE);
            for index in 0..items.len() {
                shape.positions[index] = Vec2::new(
                    config.origin.x + (index % columns) as f32 * (size.w + gap),
                    config.origin.y + (index / columns) as f32 * (size.h + gap),
                );
                shape.footprints[index] = Some(Footprint::Rect { size });
            }
            Some(shape)
        },
        Arrangement::Table(config) => Some(table::shape(config, items)),
        _ => None,
    }
}

pub(crate) fn is_per_item(arrangement: &Arrangement) -> bool {
    matches!(
        arrangement,
        Arrangement::Spiral(_)
            | Arrangement::Grid(_)
            | Arrangement::Geographic(_)
            | Arrangement::Hulls(_)
    )
}

pub(crate) fn numeric_axis(item: &ScoreItem) -> Option<f64> {
    match &item.axis {
        Some(AxisValue::Numeric(value)) => Some(*value),
        _ => None,
    }
}

pub(crate) fn categorical_axis(item: &ScoreItem) -> Option<&str> {
    match &item.axis {
        Some(AxisValue::Categorical(tag)) => Some(tag.as_str()),
        _ => None,
    }
}

pub(crate) fn disclosed_position(item: &ScoreItem, origin: Vec2) -> Vec2 {
    match item.placement {
        Placement::Coordinate(at) => at,
        _ => origin,
    }
}

pub(crate) fn stable_hash(item: &ScoreItem) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in item
        .source
        .adapter
        .as_bytes()
        .iter()
        .chain(b"\x1f")
        .chain(item.source.id.as_bytes())
    {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub(crate) fn place_rotated(origin: Vec2, offset: Vec2, radians: f32) -> Vec2 {
    let (sin, cos) = crate::math::sin_cos(radians);
    Vec2::new(
        origin.x + offset.x * cos - offset.y * sin,
        origin.y + offset.x * sin + offset.y * cos,
    )
}

pub(crate) fn centered(index: usize, count: usize, gap: f32) -> f32 {
    (index as f32 - (count.saturating_sub(1) as f32) / 2.0) * gap
}

#[cfg(test)]
pub(crate) mod tests {
    use sceno::{AxisValue, Footprint, Representation, ScoreItem, Size2, SourceRef, Vec2};

    pub(crate) fn card(id: u32) -> ScoreItem {
        ScoreItem {
            source: SourceRef::new("fixture", id.to_string()),
            ordinal: id,
            footprint: Footprint::Rect {
                size: Size2::new(36.0, 36.0),
            },
            representation: Representation::Card,
            placement: sceno::Placement::Ordinal,
            layer: 0,
            visible: true,
            axis: None,
            embedding: None,
            weight: None,
        }
    }

    pub(crate) fn item_with_axis(id: u32, axis: Option<AxisValue>) -> ScoreItem {
        ScoreItem { axis, ..card(id) }
    }

    pub(crate) fn item_with_embedding(id: u32, embedding: Option<Vec2>) -> ScoreItem {
        ScoreItem {
            embedding,
            ..card(id)
        }
    }

    pub(crate) fn item_with_weight(id: u32, ring: f64, weight: f32) -> ScoreItem {
        ScoreItem {
            axis: Some(AxisValue::Numeric(ring)),
            weight: Some(weight),
            ..card(id)
        }
    }

    pub(crate) fn items(owned: &[ScoreItem]) -> Vec<&ScoreItem> {
        owned.iter().collect()
    }
}
