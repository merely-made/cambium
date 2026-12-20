use sceno::{Footprint, Hold, InstanceId, Rect, Scene, Transform2, Vec2};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Relaxation {
    pub steps: u32,
    pub repulsion: f32,
    pub spring: f32,
    pub rest_length: f32,
    pub role: Hold,
    pub anchor_pull: f32,
    pub damping: f32,
    pub dt: f32,
}

impl Default for Relaxation {
    fn default() -> Self {
        Self {
            steps: 60,
            repulsion: 900.0,
            spring: 0.6,
            rest_length: 40.0,
            role: Hold::Seeded,
            anchor_pull: 0.25,
            damping: 0.82,
            dt: 0.1,
        }
    }
}

impl Relaxation {
    pub fn untethered(mut self) -> Self {
        self.role = Hold::Seeded;
        self
    }

    pub fn anchored(mut self) -> Self {
        self.role = Hold::Anchored;
        self
    }
}

fn item_clearance(footprint: &Footprint) -> f32 {
    footprint
        .bounds()
        .map(|b| b.size.w.max(b.size.h) * 0.5)
        .unwrap_or(0.0)
}

fn placed_bounds(footprint: &Footprint, transform: Transform2) -> Option<Rect> {
    let local = footprint.bounds()?;
    let min = local.origin;
    let max = Vec2::new(local.origin.x + local.size.w, local.origin.y + local.size.h);
    let corners = [
        transform.apply(min),
        transform.apply(Vec2::new(max.x, min.y)),
        transform.apply(max),
        transform.apply(Vec2::new(min.x, max.y)),
    ];
    let (mut min_x, mut min_y, mut max_x, mut max_y) =
        (corners[0].x, corners[0].y, corners[0].x, corners[0].y);
    for corner in &corners[1..] {
        min_x = min_x.min(corner.x);
        min_y = min_y.min(corner.y);
        max_x = max_x.max(corner.x);
        max_y = max_y.max(corner.y);
    }
    Some(Rect::new(
        Vec2::new(min_x, min_y),
        sceno::Size2::new(max_x - min_x, max_y - min_y),
    ))
}

fn separating_shift(item: Rect, obstacle: Rect) -> Option<Vec2> {
    let item_max = Vec2::new(item.origin.x + item.size.w, item.origin.y + item.size.h);
    let obstacle_max = Vec2::new(
        obstacle.origin.x + obstacle.size.w,
        obstacle.origin.y + obstacle.size.h,
    );
    if item_max.x <= obstacle.origin.x
        || obstacle_max.x <= item.origin.x
        || item_max.y <= obstacle.origin.y
        || obstacle_max.y <= item.origin.y
    {
        return None;
    }
    let candidates = [
        Vec2::new(obstacle.origin.x - item_max.x, 0.0),
        Vec2::new(obstacle_max.x - item.origin.x, 0.0),
        Vec2::new(0.0, obstacle.origin.y - item_max.y),
        Vec2::new(0.0, obstacle_max.y - item.origin.y),
    ];
    candidates.into_iter().min_by(|left, right| {
        let left_len = left.x.abs() + left.y.abs();
        let right_len = right.x.abs() + right.y.abs();
        left_len.total_cmp(&right_len)
    })
}

pub fn relax(scene: &mut Scene, settings: &Relaxation) {
    relax_holding(scene, settings, &[]);
}

pub fn relax_holding(scene: &mut Scene, settings: &Relaxation, immovable: &[InstanceId]) {
    let roles: Vec<_> = immovable.iter().map(|i| (*i, Hold::Pinned)).collect();
    relax_roles(scene, settings, &roles);
}

pub fn relax_roles(scene: &mut Scene, settings: &Relaxation, roles: &[(InstanceId, Hold)]) {
    if settings.steps == 0 || scene.items.is_empty() {
        return;
    }
    let mut role = vec![settings.role; scene.items.len()];
    for (instance, hold) in roles {
        if let Some(slot) = role.get_mut(instance.0 as usize) {
            *slot = *hold;
        }
    }
    let mut held: Vec<bool> = role.iter().map(|r| *r == Hold::Pinned).collect();
    for honored in &scene.honored_holds {
        if let Some(slot) = held.get_mut(honored.instance.0 as usize) {
            *slot = true;
        }
    }
    let anchors: Vec<Vec2> = scene
        .items
        .iter()
        .map(|item| item.transform.translate)
        .collect();
    let clearances: Vec<f32> = scene
        .items
        .iter()
        .map(|item| item_clearance(&item.footprint))
        .collect();
    let mut velocities = vec![Vec2::ZERO; scene.items.len()];

    for _ in 0..settings.steps {
        let positions: Vec<Vec2> = scene
            .items
            .iter()
            .map(|item| item.transform.translate)
            .collect();
        let mut forces = vec![Vec2::ZERO; positions.len()];

        if settings.repulsion > 0.0 {
            for a in 0..positions.len() {
                for b in (a + 1)..positions.len() {
                    let delta = Vec2::new(
                        positions[b].x - positions[a].x,
                        positions[b].y - positions[a].y,
                    );
                    let touching = (clearances[a] + clearances[b]).max(1.0);
                    let distance = (delta.x * delta.x + delta.y * delta.y).sqrt();
                    if distance < 1e-4 {
                        forces[a].x -= settings.repulsion;
                        forces[b].x += settings.repulsion;
                        continue;
                    }
                    let push = settings.repulsion * touching / (distance * distance);
                    let (ux, uy) = (delta.x / distance, delta.y / distance);
                    forces[a].x -= ux * push;
                    forces[a].y -= uy * push;
                    forces[b].x += ux * push;
                    forces[b].y += uy * push;
                }
            }

            for (index, item) in scene.items.iter().enumerate() {
                let Some(item_bounds) = placed_bounds(&item.footprint, item.transform) else {
                    continue;
                };
                for backdrop in scene
                    .backdrops
                    .iter()
                    .filter(|backdrop| backdrop.collidable && backdrop.space == item.space)
                {
                    let Some(obstacle) = placed_bounds(&backdrop.footprint, backdrop.transform)
                    else {
                        continue;
                    };
                    let Some(shift) = separating_shift(item_bounds, obstacle) else {
                        continue;
                    };
                    let extent = obstacle.size.w.max(obstacle.size.h).max(1.0);
                    let strength = settings.repulsion / extent;
                    forces[index].x += shift.x * strength;
                    forces[index].y += shift.y * strength;
                }
            }
        }

        if settings.spring > 0.0 {
            for relation in &scene.relations {
                let (a, b) = (relation.from.0 as usize, relation.to.0 as usize);
                if a == b || a >= positions.len() || b >= positions.len() {
                    continue;
                }
                let delta = Vec2::new(
                    positions[b].x - positions[a].x,
                    positions[b].y - positions[a].y,
                );
                let distance = (delta.x * delta.x + delta.y * delta.y).sqrt();
                if distance < 1e-4 {
                    continue;
                }
                let weight = relation.weight.unwrap_or(1.0).clamp(0.0, 1.0).max(0.05);
                let pull = settings.spring * weight * (distance - settings.rest_length);
                let (ux, uy) = (delta.x / distance, delta.y / distance);
                forces[a].x += ux * pull;
                forces[a].y += uy * pull;
                forces[b].x -= ux * pull;
                forces[b].y -= uy * pull;
            }
        }

        if settings.anchor_pull > 0.0 {
            for (index, anchor) in anchors.iter().enumerate() {
                if role[index] != Hold::Anchored {
                    continue;
                }
                forces[index].x += (anchor.x - positions[index].x) * settings.anchor_pull;
                forces[index].y += (anchor.y - positions[index].y) * settings.anchor_pull;
            }
        }

        for (index, item) in scene.items.iter_mut().enumerate() {
            if held[index] {
                continue;
            }
            velocities[index].x =
                (velocities[index].x + forces[index].x * settings.dt) * settings.damping;
            velocities[index].y =
                (velocities[index].y + forces[index].y * settings.dt) * settings.damping;
            item.transform.translate.x += velocities[index].x * settings.dt;
            item.transform.translate.y += velocities[index].y * settings.dt;
        }
    }

    for (index, item) in scene.items.iter_mut().enumerate() {
        if role[index] == Hold::Anchored && !held[index] {
            item.transform.translate = anchors[index];
        }
    }

    if let Some(first) = scene.items.first() {
        let mut bounds = sceno::Rect::new(first.transform.translate, sceno::Size2::new(0.0, 0.0));
        for item in &scene.items {
            bounds = bounds.union(sceno::Rect::new(
                item.transform.translate,
                sceno::Size2::new(0.0, 0.0),
            ));
        }
        scene.bounds = bounds;
    }
    crate::relation_forms::refresh_scene(scene);
}

#[cfg(test)]
#[path = "relax/tests.rs"]
mod tests;
