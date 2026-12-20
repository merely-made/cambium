use std::collections::BTreeMap;
use std::fmt;

use sceno::{
    Footprint, InstanceId, ProjectedItem, Rect, Representation, Scene, Size2, SourceRef,
    Transform2, Vec2,
};
use serde::{Deserialize, Serialize};

pub const MATRIX_DERIVATION_ADAPTER: &str = "scenomise.matrix-derivation/v1";

pub const AXIS_INPUT_PROVENANCE: &str = "axis input";

pub const MATRIX_CELL_SIZE: f32 = 64.0;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatrixAxisSource {
    pub source: SourceRef,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatrixAxis {
    pub authority: String,
    pub record: String,
    pub reading: String,
    pub focus: Option<String>,
    pub generation: String,
    pub sources: Vec<MatrixAxisSource>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatrixCellKind {
    Relation,
    IdentityMatch,
    Absence,
    Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatrixContributor {
    pub authority: String,
    pub source: SourceRef,
    pub provenance: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatrixCell {
    pub row: SourceRef,
    pub column: SourceRef,
    pub source: SourceRef,
    pub kind: MatrixCellKind,
    pub value: String,
    pub description: String,
    pub contributors: Vec<MatrixContributor>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Matrix {
    pub rows: MatrixAxis,
    pub columns: MatrixAxis,
    pub cells: Vec<MatrixCell>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CellReading {
    NoRelation,
    Relations(Vec<MatrixContributor>),
    Value(String),
    NoValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatrixRole {
    Rows,
    Columns,
}

impl fmt::Display for MatrixRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Rows => "row",
            Self::Columns => "column",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatrixError {
    UnnamedAxis(MatrixRole),
    EmptyAxis(MatrixRole),
    DuplicateSource { axis: MatrixRole, source: SourceRef },
    IdenticalAxes,
    Unresolved {
        row: SourceRef,
        column: SourceRef,
        message: String,
    },
}

impl fmt::Display for MatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnnamedAxis(axis) => {
                write!(
                    f,
                    "the {axis} axis needs an authority, a record, and a reading"
                )
            },
            Self::EmptyAxis(axis) => write!(f, "the {axis} axis produced no sources"),
            Self::DuplicateSource { axis, source } => write!(
                f,
                "the {axis} axis lists {}:{} twice",
                source.adapter, source.id
            ),
            Self::IdenticalAxes => {
                write!(f, "matrix axes must be independently produced readings")
            },
            Self::Unresolved {
                row,
                column,
                message,
            } => write!(
                f,
                "could not read the cell at {} by {}: {message}",
                row.id, column.id
            ),
        }
    }
}

impl std::error::Error for MatrixError {}

pub fn derive_matrix(
    rows: MatrixAxis,
    columns: MatrixAxis,
    mut resolve: impl FnMut(&MatrixAxisSource, &MatrixAxisSource) -> Result<CellReading, String>,
) -> Result<Matrix, MatrixError> {
    for (axis, role) in [(&rows, MatrixRole::Rows), (&columns, MatrixRole::Columns)] {
        if [&axis.authority, &axis.record, &axis.reading]
            .iter()
            .any(|name| name.trim().is_empty())
        {
            return Err(MatrixError::UnnamedAxis(role));
        }
    }
    if rows.authority == columns.authority
        && rows.reading == columns.reading
        && rows.focus == columns.focus
    {
        return Err(MatrixError::IdenticalAxes);
    }
    for (axis, role) in [(&rows, MatrixRole::Rows), (&columns, MatrixRole::Columns)] {
        if axis.sources.is_empty() {
            return Err(MatrixError::EmptyAxis(role));
        }
        let mut seen = std::collections::HashSet::new();
        if let Some(repeat) = axis
            .sources
            .iter()
            .find(|entry| !seen.insert(&entry.source))
        {
            return Err(MatrixError::DuplicateSource {
                axis: role,
                source: repeat.source.clone(),
            });
        }
    }

    let mut cells = Vec::with_capacity(rows.sources.len() * columns.sources.len());
    for row in &rows.sources {
        for column in &columns.sources {
            let reading = resolve(row, column).map_err(|message| MatrixError::Unresolved {
                row: row.source.clone(),
                column: column.source.clone(),
                message,
            })?;
            cells.push(cell(&rows, row, &columns, column, reading));
        }
    }
    Ok(Matrix {
        rows,
        columns,
        cells,
    })
}

fn cell(
    rows: &MatrixAxis,
    row: &MatrixAxisSource,
    columns: &MatrixAxis,
    column: &MatrixAxisSource,
    reading: CellReading,
) -> MatrixCell {
    let axis_inputs = || {
        ordered([
            MatrixContributor {
                authority: rows.authority.clone(),
                source: row.source.clone(),
                provenance: AXIS_INPUT_PROVENANCE.into(),
            },
            MatrixContributor {
                authority: columns.authority.clone(),
                source: column.source.clone(),
                provenance: AXIS_INPUT_PROVENANCE.into(),
            },
        ])
    };
    let derived = |kind: &str| {
        SourceRef::new(
            MATRIX_DERIVATION_ADAPTER,
            format!("{kind}:{}:{}", row.source.id, column.source.id),
        )
    };
    let (kind, source, value, description, contributors) = match reading {
        CellReading::Relations(relations) if !relations.is_empty() => {
            let contributors = ordered(relations);
            let count = contributors.len();
            let ids = contributors
                .iter()
                .map(|contributor| contributor.source.id.as_str())
                .collect::<Vec<_>>()
                .join("+");
            (
                MatrixCellKind::Relation,
                SourceRef::new(contributors[0].source.adapter.clone(), ids),
                "relation".to_owned(),
                format!(
                    "{count} relation{} from {} to {}",
                    if count == 1 { "" } else { "s" },
                    row.label,
                    column.label
                ),
                contributors,
            )
        },
        CellReading::Relations(_) | CellReading::NoRelation if row.source == column.source => (
            MatrixCellKind::IdentityMatch,
            SourceRef::new(
                MATRIX_DERIVATION_ADAPTER,
                format!("identity:{}", row.source.id),
            ),
            "same source".to_owned(),
            format!("{} is present in both readings", row.label),
            axis_inputs(),
        ),
        CellReading::Relations(_) | CellReading::NoRelation => (
            MatrixCellKind::Absence,
            derived("absence"),
            "no relation".to_owned(),
            format!("No direct relation from {} to {}", row.label, column.label),
            axis_inputs(),
        ),
        CellReading::Value(value) => (
            MatrixCellKind::Value,
            derived("value"),
            value.clone(),
            format!("{} {}: {value}", row.label, column.label),
            axis_inputs(),
        ),
        CellReading::NoValue => (
            MatrixCellKind::Absence,
            derived("absence"),
            "no value".to_owned(),
            format!("{} has no {}", row.label, column.label),
            axis_inputs(),
        ),
    };
    MatrixCell {
        row: row.source.clone(),
        column: column.source.clone(),
        source,
        kind,
        value,
        description,
        contributors,
    }
}

fn ordered(contributors: impl IntoIterator<Item = MatrixContributor>) -> Vec<MatrixContributor> {
    let mut by_key = BTreeMap::new();
    for contributor in contributors {
        by_key
            .entry((
                contributor.authority.clone(),
                contributor.source.id.clone(),
                contributor.source.adapter.clone(),
            ))
            .or_insert(contributor);
    }
    by_key.into_values().collect()
}

impl Matrix {
    pub fn cell(&self, row: usize, column: usize) -> Option<&MatrixCell> {
        if column >= self.columns.sources.len() {
            return None;
        }
        self.cells.get(row * self.columns.sources.len() + column)
    }

    pub fn cell_instance(&self, index: usize) -> InstanceId {
        InstanceId((self.rows.sources.len() + self.columns.sources.len() + index) as u32)
    }

    pub fn row_instance(&self, index: usize) -> InstanceId {
        InstanceId(index as u32)
    }

    pub fn column_instance(&self, index: usize) -> InstanceId {
        InstanceId((self.rows.sources.len() + index) as u32)
    }

    pub fn scene(&self, generation: u64) -> Scene {
        let mut scene = Scene::new();
        scene.generation = generation;
        let footprint = Footprint::Rect {
            size: Size2::new(MATRIX_CELL_SIZE - 8.0, MATRIX_CELL_SIZE - 8.0),
        };
        let mut interner = sceno::SourceInterner::for_scene(&scene);
        let mut push = |scene: &mut Scene,
                        source: &SourceRef,
                        at: (usize, usize),
                        kind: &str,
                        layer: i16,
                        channels: Vec<(String, f32)>| {
            let source = interner.intern(scene, source.clone());
            scene.items.push(ProjectedItem {
                source,
                space: Scene::WORLD,
                transform: Transform2::translation(
                    at.0 as f32 * MATRIX_CELL_SIZE,
                    at.1 as f32 * MATRIX_CELL_SIZE,
                ),
                footprint: footprint.clone(),
                representation: Representation::Open { kind: kind.into() },
                layer,
                visible: true,
                hit: None,
                channels,
            });
        };
        for (index, row) in self.rows.sources.iter().enumerate() {
            push(
                &mut scene,
                &row.source,
                (0, index + 1),
                "matrix.row-heading",
                1,
                Vec::new(),
            );
        }
        for (index, column) in self.columns.sources.iter().enumerate() {
            push(
                &mut scene,
                &column.source,
                (index + 1, 0),
                "matrix.column-heading",
                1,
                Vec::new(),
            );
        }
        let width = self.columns.sources.len();
        for (index, cell) in self.cells.iter().enumerate() {
            let kind = match cell.kind {
                MatrixCellKind::Relation => "matrix.relation-cell",
                MatrixCellKind::IdentityMatch => "matrix.identity-cell",
                MatrixCellKind::Absence => "matrix.absence-cell",
                MatrixCellKind::Value => "matrix.value-cell",
            };
            let value = if cell.kind == MatrixCellKind::Absence {
                0.0
            } else {
                1.0
            };
            push(
                &mut scene,
                &cell.source,
                (index % width + 1, index / width + 1),
                kind,
                0,
                vec![("matrix.value".into(), value)],
            );
        }
        scene.bounds = Rect::new(
            Vec2::ZERO,
            Size2::new(
                (width as f32 + 1.0) * MATRIX_CELL_SIZE,
                (self.rows.sources.len() as f32 + 1.0) * MATRIX_CELL_SIZE,
            ),
        );
        scene
    }
}

#[cfg(test)]
#[path = "matrix_tests.rs"]
mod tests;
