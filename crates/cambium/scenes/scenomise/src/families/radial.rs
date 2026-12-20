use std::collections::BTreeMap;

use sceno::{Radial, RadialAngularPolicy, RadialUnreachablePolicy, ScoreItem, Vec2};

use super::{disclosed_position, numeric_axis, stable_hash};

pub(super) fn place(config: &Radial, items: &[&ScoreItem]) -> Vec<Vec2> {
    let mut rings: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut unreachable: Vec<usize> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match ring_of(item) {
            Some(ring) => rings.entry(ring).or_default().push(index),
            None => unreachable.push(index),
        }
    }

    let mut placed = vec![Vec2::ZERO; items.len()];
    for (ring, members) in &rings {
        distribute(config, items, members, *ring, &mut placed);
    }

    if !unreachable.is_empty() {
        match config.unreachable_policy {
            RadialUnreachablePolicy::OuterRing => {
                let outer = rings.keys().next_back().map_or(0, |deepest| deepest + 1);
                distribute(config, items, &unreachable, outer, &mut placed);
            },
            RadialUnreachablePolicy::Center => {
                for index in unreachable {
                    placed[index] = config.center;
                }
            },
            RadialUnreachablePolicy::LeaveInPlace => {
                for index in unreachable {
                    placed[index] = disclosed_position(items[index], config.center);
                }
            },
        }
    }
    placed
}

fn distribute(
    config: &Radial,
    items: &[&ScoreItem],
    members: &[usize],
    ring: u32,
    placed: &mut [Vec2],
) {
    let radius = ring as f32 * config.ring_spacing;
    if radius == 0.0 {
        for index in members {
            placed[*index] = config.center;
        }
        return;
    }

    let mut order: Vec<usize> = members.to_vec();
    if matches!(config.angular_policy, RadialAngularPolicy::HashSorted) {
        order.sort_by_key(|index| stable_hash(items[*index]));
    }

    let at_angle = |angle: f32| {
        Vec2::new(
            config.center.x + radius * crate::math::cos(angle),
            config.center.y + radius * crate::math::sin(angle),
        )
    };

    match config.angular_policy {
        RadialAngularPolicy::Uniform | RadialAngularPolicy::HashSorted => {
            let step = std::f32::consts::TAU / order.len() as f32;
            for (slot, index) in order.iter().enumerate() {
                placed[*index] = at_angle(config.rotation_offset + slot as f32 * step);
            }
        },
        RadialAngularPolicy::Weighted => {
            let weights: Vec<f32> = order
                .iter()
                .map(|index| items[*index].weight.unwrap_or(1.0).max(0.0))
                .collect();
            let total: f32 = weights.iter().sum();
            let mut cursor = config.rotation_offset;
            for (slot, index) in order.iter().enumerate() {
                let arc = if total > 0.0 {
                    std::f32::consts::TAU * weights[slot] / total
                } else {
                    std::f32::consts::TAU / order.len() as f32
                };
                placed[*index] = at_angle(cursor + arc * 0.5);
                cursor += arc;
            }
        },
    }
}

fn ring_of(item: &ScoreItem) -> Option<u32> {
    let value = numeric_axis(item)?.round();
    (value >= 0.0).then_some(value as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::families::tests::{item_with_axis, item_with_weight, items};
    use sceno::AxisValue;

    fn ring(id: u32, ring: f64) -> ScoreItem {
        item_with_axis(id, Some(AxisValue::Numeric(ring)))
    }

    fn radius_of(config: &Radial, at: Vec2) -> f32 {
        ((at.x - config.center.x).powi(2) + (at.y - config.center.y).powi(2)).sqrt()
    }

    #[test]
    fn ring_index_selects_the_radius() {
        let config = Radial::default();
        let owned = vec![ring(0, 0.0), ring(1, 1.0), ring(2, 2.0)];
        let placed = place(&config, &items(&owned));
        assert!((radius_of(&config, placed[0])).abs() < 1e-4);
        assert!((radius_of(&config, placed[1]) - config.ring_spacing).abs() < 1e-3);
        assert!((radius_of(&config, placed[2]) - 2.0 * config.ring_spacing).abs() < 1e-3);
    }

    #[test]
    fn a_ring_spreads_its_members_around_the_circle() {
        let config = Radial::default();
        let owned = vec![ring(0, 1.0), ring(1, 1.0), ring(2, 1.0)];
        let placed = place(&config, &items(&owned));
        for (index, a) in placed.iter().enumerate() {
            for b in &placed[index + 1..] {
                assert!((a.x - b.x).abs() > 1e-3 || (a.y - b.y).abs() > 1e-3);
            }
        }
    }

    #[test]
    fn the_first_uniform_slot_sits_exactly_on_the_rotation_offset() {
        let config = Radial {
            rotation_offset: 0.0,
            ..Radial::default()
        };
        let owned = vec![ring(0, 1.0), ring(1, 1.0), ring(2, 1.0), ring(3, 1.0)];
        let placed = place(&config, &items(&owned));
        assert!(
            (placed[0].x - config.ring_spacing).abs() < 1e-3,
            "{:?}",
            placed[0]
        );
        assert!(placed[0].y.abs() < 1e-3, "{:?}", placed[0]);
    }

    #[test]
    fn weighted_slots_give_a_hub_more_room_than_a_leaf() {
        let config = Radial {
            angular_policy: RadialAngularPolicy::Weighted,
            ..Radial::default()
        };
        let owned = vec![
            item_with_weight(0, 1.0, 9.0),
            item_with_weight(1, 1.0, 1.0),
            item_with_weight(2, 1.0, 1.0),
            item_with_weight(3, 1.0, 1.0),
        ];
        let placed = place(&config, &items(&owned));
        let angle = |at: Vec2| (at.y - config.center.y).atan2(at.x - config.center.x);
        let hub_to_first_leaf = (angle(placed[1]) - angle(placed[0])).abs();
        let leaf_to_leaf = (angle(placed[2]) - angle(placed[1])).abs();
        assert!(
            hub_to_first_leaf > leaf_to_leaf,
            "hub {hub_to_first_leaf} vs leaf {leaf_to_leaf}"
        );
    }

    #[test]
    fn absent_weights_fall_back_to_an_even_split() {
        let config = Radial {
            angular_policy: RadialAngularPolicy::Weighted,
            ..Radial::default()
        };
        let owned = vec![ring(0, 1.0), ring(1, 1.0)];
        let placed = place(&config, &items(&owned));
        for point in &placed {
            assert!(point.x.is_finite() && point.y.is_finite(), "{point:?}");
        }
        assert!((radius_of(&config, placed[0]) - config.ring_spacing).abs() < 1e-3);
    }

    #[test]
    fn an_undisclosed_ring_takes_the_outer_ring() {
        let config = Radial::default();
        let owned = vec![ring(0, 0.0), ring(1, 1.0), item_with_axis(2, None)];
        let placed = place(&config, &items(&owned));
        assert!(
            radius_of(&config, placed[2]) > radius_of(&config, placed[1]),
            "the unreachable item sits outside the deepest ring"
        );
    }

    #[test]
    fn a_negative_ring_is_unassigned_not_the_centre() {
        let config = Radial::default();
        let owned = vec![ring(0, 2.0), ring(1, -1.0)];
        let placed = place(&config, &items(&owned));
        assert!(
            radius_of(&config, placed[1]) > radius_of(&config, placed[0]),
            "a negative ring is unassigned, not the focus"
        );
    }
}
