use std::cmp::Ordering;
use std::collections::BTreeMap;

use sceno::SourceRef;
use serde::{Deserialize, Serialize};

use crate::{PublicSourceRevision, SourceBinding, temporal};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionFieldType {
    Text,
    Number,
    Boolean,
    Reference,
    Date,
    DateTime,
    List(ProjectionItemType),
}

impl ProjectionFieldType {
    pub const ALL: [Self; 12] = [
        Self::Text,
        Self::Number,
        Self::Boolean,
        Self::Reference,
        Self::Date,
        Self::DateTime,
        Self::List(ProjectionItemType::Text),
        Self::List(ProjectionItemType::Number),
        Self::List(ProjectionItemType::Boolean),
        Self::List(ProjectionItemType::Reference),
        Self::List(ProjectionItemType::Date),
        Self::List(ProjectionItemType::DateTime),
    ];
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionItemType {
    Text,
    Number,
    Boolean,
    Reference,
    Date,
    DateTime,
}

impl From<ProjectionItemType> for ProjectionFieldType {
    fn from(item: ProjectionItemType) -> Self {
        match item {
            ProjectionItemType::Text => Self::Text,
            ProjectionItemType::Number => Self::Number,
            ProjectionItemType::Boolean => Self::Boolean,
            ProjectionItemType::Reference => Self::Reference,
            ProjectionItemType::Date => Self::Date,
            ProjectionItemType::DateTime => Self::DateTime,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "value")]
pub enum ProjectionValue {
    Text(String),
    Number(f64),
    Boolean(bool),
    Reference(SourceRef),
    Date(String),
    DateTime(String),
    List(Vec<ProjectionValue>),
}

impl ProjectionValue {
    pub fn field_type(&self) -> Option<ProjectionFieldType> {
        Some(match self {
            Self::Text(_) => ProjectionFieldType::Text,
            Self::Number(_) => ProjectionFieldType::Number,
            Self::Boolean(_) => ProjectionFieldType::Boolean,
            Self::Reference(_) => ProjectionFieldType::Reference,
            Self::Date(_) => ProjectionFieldType::Date,
            Self::DateTime(_) => ProjectionFieldType::DateTime,
            Self::List(items) => {
                let first = item_type(items.first()?)?;
                if items.iter().any(|item| item_type(item) != Some(first)) {
                    return None;
                }
                ProjectionFieldType::List(first)
            },
        })
    }

    pub fn refusal(&self, field_type: ProjectionFieldType) -> Option<String> {
        match (self, field_type) {
            (Self::List(items), ProjectionFieldType::List(item)) => {
                items.iter().enumerate().find_map(|(index, value)| {
                    if matches!(value, Self::List(_)) {
                        return Some(format!(
                            "item {index} is a list; a list of lists is refused"
                        ));
                    }
                    value
                        .refusal(item.into())
                        .map(|why| format!("item {index}: {why}"))
                })
            },
            (Self::Reference(source), ProjectionFieldType::Reference) => {
                (source.adapter.trim().is_empty() || source.id.trim().is_empty())
                    .then(|| "a reference needs an adapter and an id".to_owned())
            },
            (Self::Date(text), ProjectionFieldType::Date) => temporal::parse_date(text).err(),
            (Self::DateTime(text), ProjectionFieldType::DateTime) => {
                temporal::parse_date_time(text).err()
            },
            (Self::Text(_), ProjectionFieldType::Text)
            | (Self::Number(_), ProjectionFieldType::Number)
            | (Self::Boolean(_), ProjectionFieldType::Boolean) => None,
            _ => Some("value does not match the disclosed field type".to_owned()),
        }
    }

    pub fn reference(&self) -> Option<&SourceRef> {
        match self {
            Self::Reference(source) => Some(source),
            _ => None,
        }
    }

    pub fn list(&self) -> Option<&[ProjectionValue]> {
        match self {
            Self::List(items) => Some(items),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(value) => Some(value),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }
}

pub fn value_words(value: &ProjectionValue) -> String {
    match value {
        ProjectionValue::Text(text)
        | ProjectionValue::Date(text)
        | ProjectionValue::DateTime(text) => text.clone(),
        ProjectionValue::Number(number) => {
            if number.is_finite() && number.fract() == 0.0 && number.abs() < 1e15 {
                format!("{}", *number as i64)
            } else {
                format!("{number}")
            }
        },
        ProjectionValue::Boolean(true) => "Yes".into(),
        ProjectionValue::Boolean(false) => "No".into(),
        ProjectionValue::Reference(source) => source.id.clone(),
        ProjectionValue::List(items) => {
            items.iter().map(value_words).collect::<Vec<_>>().join(", ")
        },
    }
}

fn item_type(value: &ProjectionValue) -> Option<ProjectionItemType> {
    Some(match value {
        ProjectionValue::Text(_) => ProjectionItemType::Text,
        ProjectionValue::Number(_) => ProjectionItemType::Number,
        ProjectionValue::Boolean(_) => ProjectionItemType::Boolean,
        ProjectionValue::Reference(_) => ProjectionItemType::Reference,
        ProjectionValue::Date(_) => ProjectionItemType::Date,
        ProjectionValue::DateTime(_) => ProjectionItemType::DateTime,
        ProjectionValue::List(_) => return None,
    })
}

pub fn compare_values(left: Option<&ProjectionValue>, right: Option<&ProjectionValue>) -> Ordering {
    match (left, right) {
        (Some(left), Some(right)) => compare_present(left, right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn compare_present(left: &ProjectionValue, right: &ProjectionValue) -> Ordering {
    use ProjectionValue as V;
    match (left, right) {
        (V::Text(a), V::Text(b)) => a.cmp(b),
        (V::Number(a), V::Number(b)) => a.total_cmp(b),
        (V::Boolean(a), V::Boolean(b)) => a.cmp(b),
        (V::Reference(a), V::Reference(b)) => (&a.adapter, &a.id).cmp(&(&b.adapter, &b.id)),
        (V::Date(a), V::Date(b)) => parsed_cmp(a, b, temporal::parse_date),
        (V::DateTime(a), V::DateTime(b)) => parsed_cmp(a, b, temporal::parse_date_time),
        (V::List(a), V::List(b)) => a
            .iter()
            .zip(b)
            .map(|(a, b)| compare_present(a, b))
            .find(|order| order.is_ne())
            .unwrap_or_else(|| a.len().cmp(&b.len())),
        _ => rank(left).cmp(&rank(right)),
    }
}

fn parsed_cmp<T: Ord, E>(a: &str, b: &str, parse: impl Fn(&str) -> Result<T, E>) -> Ordering {
    match (parse(a).ok(), parse(b).ok()) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => a.cmp(b),
    }
}

fn rank(value: &ProjectionValue) -> u8 {
    match value {
        ProjectionValue::Text(_) => 0,
        ProjectionValue::Number(_) => 1,
        ProjectionValue::Boolean(_) => 2,
        ProjectionValue::Reference(_) => 3,
        ProjectionValue::Date(_) => 4,
        ProjectionValue::DateTime(_) => 5,
        ProjectionValue::List(_) => 6,
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectionOccurrence {
    pub occurrence_id: String,
    pub source: SourceRef,
    pub values: BTreeMap<String, ProjectionValue>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
}

impl ProjectionOccurrence {
    pub fn new(
        occurrence_id: impl Into<String>,
        source: SourceRef,
        values: BTreeMap<String, ProjectionValue>,
    ) -> Self {
        Self {
            occurrence_id: occurrence_id.into(),
            source,
            values,
            classes: Vec::new(),
        }
    }

    pub fn with_classes(mut self, classes: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.classes = classes.into_iter().map(Into::into).collect();
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectionDataset {
    pub source: SourceBinding,
    pub revision: PublicSourceRevision,
    pub fields: BTreeMap<String, ProjectionFieldType>,
    pub occurrences: Vec<ProjectionOccurrence>,
}

#[cfg(test)]
#[path = "dataset_tests.rs"]
mod tests;
