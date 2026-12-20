use sceno::{Frame, InstanceId, Rect, Size2, Table, Vec2};
use scenograph::ProjectionDefinition;
use scenograph::table::{TableSelection, TableTarget};

use crate::projection::CompiledProjection;

#[derive(Clone, Debug, PartialEq)]
pub struct TableColumn {
    pub field: String,
    pub name: String,
    pub x: f32,
    pub width: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TableHit {
    Header { field: String },
    Cell(TableTarget),
    Heading(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableLayout {
    pub table: Table,
    pub columns: Vec<TableColumn>,
}

impl TableLayout {
    pub fn of(compiled: &CompiledProjection, definition: &ProjectionDefinition) -> Option<Self> {
        let sceno::Arrangement::Table(config) = &compiled.score.arrangement else {
            return None;
        };
        let mut table = config.clone();
        if let Some(Frame::Flow { origin, .. } | Frame::Unbounded { origin }) =
            &compiled.score.frame
        {
            table.origin = *origin;
        }
        let listed: Vec<(String, String)> = if definition.fields.is_empty() {
            let label = match &definition.encoding.label {
                Some(scenograph::Channel::Field(path)) => path.clone(),
                _ => String::new(),
            };
            vec![(label.clone(), label)]
        } else {
            definition
                .fields
                .iter()
                .map(|field| (field.path.clone(), field.name.clone()))
                .collect()
        };
        let columns = listed
            .into_iter()
            .zip(&table.columns)
            .enumerate()
            .map(|(index, ((field, name), width))| TableColumn {
                field,
                name,
                x: table.column_x(index),
                width: *width,
            })
            .collect();
        Some(Self { table, columns })
    }

    pub fn pick(&self, compiled: &CompiledProjection, world: Vec2) -> Option<TableHit> {
        let hit_row = compiled
            .scene
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.visible)
            .filter_map(|(index, item)| {
                let to_world = compiled.scene.to_world(item.space)?.then(&item.transform);
                let local = to_world.inverse()?.apply(world);
                item.footprint
                    .contains(local)
                    .then(|| (item.layer, index, local, item.footprint.bounds()))
            })
            .max_by_key(|(layer, index, ..)| (*layer, *index));
        if let Some((_, index, local, Some(bounds))) = hit_row {
            let column = self.table.column_at(local.x - bounds.origin.x)?;
            let row = compiled
                .occurrence_by_instance
                .get(&InstanceId(index as u32))?;
            return Some(TableHit::Cell(TableTarget::cell(
                row.clone(),
                self.columns.get(column)?.field.clone(),
            )));
        }
        let across =
            world.x >= self.table.origin.x && world.x < self.table.origin.x + self.table.width();
        if across
            && let Some(sceno::TableBand::Heading(index)) = self
                .table
                .band_at(world.y, compiled.occurrence_by_instance.len())
        {
            return Some(TableHit::Heading(index));
        }
        let header = self.table.header_rect();
        let inside = world.y >= header.origin.y && world.y < header.origin.y + header.size.h;
        let column = self.table.column_at(world.x - header.origin.x);
        match (inside, column) {
            (true, Some(column)) => Some(TableHit::Header {
                field: self.columns.get(column)?.field.clone(),
            }),
            _ => None,
        }
    }

    pub fn target_rect(&self, compiled: &CompiledProjection, target: &TableTarget) -> Option<Rect> {
        let instance = compiled.instance_by_occurrence.get(&target.row)?;
        let item = compiled.scene.items.get(instance.0 as usize)?;
        let bounds = item.footprint.bounds()?;
        let (left, width) = match &target.field {
            None => (0.0, bounds.size.w),
            Some(field) => {
                let column = self.columns.iter().find(|column| &column.field == field)?;
                (column.x, column.width)
            },
        };
        let to_world = compiled.scene.to_world(item.space)?.then(&item.transform);
        let corners = [
            Vec2::new(bounds.origin.x + left, bounds.origin.y),
            Vec2::new(
                bounds.origin.x + left + width,
                bounds.origin.y + bounds.size.h,
            ),
        ]
        .map(|corner| to_world.apply(corner));
        let min = Vec2::new(
            corners[0].x.min(corners[1].x),
            corners[0].y.min(corners[1].y),
        );
        let max = Vec2::new(
            corners[0].x.max(corners[1].x),
            corners[0].y.max(corners[1].y),
        );
        Some(Rect::new(min, Size2::new(max.x - min.x, max.y - min.y)))
    }

    pub fn heading_rect(&self, index: usize) -> Option<Rect> {
        self.table.heading_rect(index)
    }

    pub fn restore(
        &self,
        compiled: &CompiledProjection,
        selection: &mut TableSelection,
    ) -> Vec<TableTarget> {
        selection.retain_present(
            |row| compiled.instance_by_occurrence.contains_key(row),
            |field| self.columns.iter().any(|column| column.field == field),
        )
    }
}

#[cfg(test)]
#[path = "table_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "table_sort_tests.rs"]
mod sort_tests;

#[cfg(test)]
#[path = "table_group_tests.rs"]
mod group_tests;
