use std::collections::BTreeMap;

use scenograph::dataset::ProjectionValue;
use scenograph::fields::DEFAULT_VIEWER;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ColumnFacts {
    pub min: f64,
    pub max: f64,
}

impl ColumnFacts {
    pub fn of<'a>(values: impl Iterator<Item = Option<&'a ProjectionValue>>) -> Self {
        let mut span: Option<(f64, f64)> = None;
        for number in values.flatten().filter_map(ProjectionValue::number) {
            if number.is_finite() {
                span = Some(span.map_or((number, number), |(lo, hi)| {
                    (lo.min(number), hi.max(number))
                }));
            }
        }
        let (min, max) = span.unwrap_or_default();
        Self { min, max }
    }

    pub fn fraction(&self, value: f64) -> f32 {
        if self.max > self.min {
            ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0) as f32
        } else {
            1.0
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CellContent {
    Empty,
    Text(String),
    Chip(String),
    Bar {
        fraction: f32,
        text: String,
    },
    Check(bool),
}

impl CellContent {
    pub fn words(&self) -> String {
        match self {
            Self::Empty => "no value".into(),
            Self::Text(text) | Self::Chip(text) | Self::Bar { text, .. } => text.clone(),
            Self::Check(true) => "yes".into(),
            Self::Check(false) => "no".into(),
        }
    }
}

pub type Viewer = fn(Option<&ProjectionValue>, &ColumnFacts) -> CellContent;

#[derive(Clone, Debug)]
pub struct TableViewers(BTreeMap<String, Viewer>);

impl TableViewers {
    pub fn built_in() -> Self {
        Self(BTreeMap::from([
            (DEFAULT_VIEWER.to_owned(), plain as Viewer),
            ("chip".to_owned(), chip as Viewer),
            ("bar".to_owned(), bar as Viewer),
            ("check".to_owned(), check as Viewer),
        ]))
    }

    pub fn with(mut self, id: impl Into<String>, viewer: Viewer) -> Self {
        self.0.insert(id.into(), viewer);
        self
    }

    pub fn get(&self, id: &str) -> Option<Viewer> {
        self.0.get(id).copied()
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
}

impl Default for TableViewers {
    fn default() -> Self {
        Self::built_in()
    }
}

pub fn plain_text(value: &ProjectionValue) -> String {
    scenograph::dataset::value_words(value)
}

fn number_text(number: f64) -> String {
    plain_text(&ProjectionValue::Number(number))
}

fn plain(value: Option<&ProjectionValue>, _: &ColumnFacts) -> CellContent {
    value.map_or(CellContent::Empty, |value| {
        CellContent::Text(plain_text(value))
    })
}

fn chip(value: Option<&ProjectionValue>, facts: &ColumnFacts) -> CellContent {
    match value {
        Some(value) if !matches!(value, ProjectionValue::List(items) if items.is_empty()) => {
            CellContent::Chip(plain_text(value))
        },
        _ => plain(value, facts),
    }
}

fn bar(value: Option<&ProjectionValue>, facts: &ColumnFacts) -> CellContent {
    match value.and_then(ProjectionValue::number) {
        Some(number) if number.is_finite() => CellContent::Bar {
            fraction: facts.fraction(number),
            text: number_text(number),
        },
        _ => plain(value, facts),
    }
}

fn check(value: Option<&ProjectionValue>, facts: &ColumnFacts) -> CellContent {
    match value {
        Some(ProjectionValue::Boolean(on)) => CellContent::Check(*on),
        _ => plain(value, facts),
    }
}
