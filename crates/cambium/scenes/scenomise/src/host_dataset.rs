pub mod folds;

use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::projection::{
    CompileIssue, CompiledProjection, CompiledRelationship, DisclosedRelationship,
    ProjectionCompiler, ProjectionDataset, relationship_disclosure_issues,
};
use scenograph::{ProjectionDefinition, PublicSourceRevision};

pub const HOST_DATASET_SCHEMA_V1: &str = "scenomise.host-dataset/v1";

pub const HOST_DATASET_SCHEMA_V2: &str = "scenomise.host-dataset/v2";

pub const MAX_HOST_DATASET_BYTES: usize = 1024 * 1024;

pub const MAX_HOST_HISTORY_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostDatasetV1 {
    pub schema: String,
    pub dataset: ProjectionDataset,
    pub relationships: Vec<DisclosedRelationship>,
    pub revisions: Vec<HostDatasetRevision>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostDatasetRevision {
    pub sequence: u64,
    pub revision: PublicSourceRevision,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HostDatasetError {
    TooLarge { bytes: usize, limit: usize },
    Malformed(String),
    UnknownSchema(Option<String>),
    UnknownKey { path: String, key: String },
    NoRevisions,
    BlankRevision { index: usize },
    RevisionOutOfOrder { index: usize },
    DuplicateRevision { revision: String },
    StaleRevision { dataset: String, latest: String },
    Relationships(Vec<CompileIssue>),
    OccurrenceIdentities(Vec<CompileIssue>),
    UnknownHistorySchema(Option<String>),
    RevisionMismatch {
        index: usize,
        revision: String,
        dataset: String,
    },
    SourceChanged { index: usize },
    ComparedFields(String),
    ComparedRelationshipFields(String),
}

impl fmt::Display for HostDatasetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { bytes, limit } => {
                write!(f, "the dataset is {bytes} bytes; the limit is {limit}")
            },
            Self::Malformed(error) => write!(f, "the dataset is malformed: {error}"),
            Self::UnknownSchema(Some(schema)) => {
                write!(
                    f,
                    "unknown dataset schema {schema}; expected {HOST_DATASET_SCHEMA_V1}"
                )
            },
            Self::UnknownSchema(None) => {
                write!(
                    f,
                    "the dataset names no schema; expected {HOST_DATASET_SCHEMA_V1}"
                )
            },
            Self::UnknownKey { path, key } if path.is_empty() => {
                write!(f, "unknown key {key} in the dataset envelope")
            },
            Self::UnknownKey { path, key } => write!(f, "unknown key {key} in {path}"),
            Self::NoRevisions => write!(f, "the dataset discloses no revisions"),
            Self::BlankRevision { index } => write!(f, "revision {index} is blank"),
            Self::RevisionOutOfOrder { index } => {
                write!(f, "revision {index} is out of order")
            },
            Self::DuplicateRevision { revision } => {
                write!(f, "revision {revision} appears twice")
            },
            Self::StaleRevision { dataset, latest } => write!(
                f,
                "the dataset is at revision {dataset}, but the latest revision is {latest}"
            ),
            Self::Relationships(issues) => {
                write!(f, "refused relationships:")?;
                for issue in issues {
                    write!(f, " {}: {};", issue.field, issue.message)?;
                }
                Ok(())
            },
            Self::OccurrenceIdentities(issues) => {
                write!(f, "refused occurrence identities:")?;
                for issue in issues {
                    write!(f, " {}: {};", issue.field, issue.message)?;
                }
                Ok(())
            },
            Self::UnknownHistorySchema(Some(schema)) => write!(
                f,
                "unknown dataset schema {schema}; expected {HOST_DATASET_SCHEMA_V2} or \
                 {HOST_DATASET_SCHEMA_V1}"
            ),
            Self::UnknownHistorySchema(None) => write!(
                f,
                "the dataset names no schema; expected {HOST_DATASET_SCHEMA_V2} or \
                 {HOST_DATASET_SCHEMA_V1}"
            ),
            Self::RevisionMismatch {
                index,
                revision,
                dataset,
            } => write!(
                f,
                "revision {index} claims {revision}, but its dataset is at revision {dataset}"
            ),
            Self::SourceChanged { index } => {
                write!(f, "revision {index} discloses another source")
            },
            Self::ComparedFields(problem) => write!(f, "the compared fields {problem}"),
            Self::ComparedRelationshipFields(problem) => {
                write!(f, "the compared relationship fields {problem}")
            },
        }
    }
}

impl std::error::Error for HostDatasetError {}

pub fn parse_host_dataset(json: &str) -> Result<HostDatasetV1, HostDatasetError> {
    if json.len() > MAX_HOST_DATASET_BYTES {
        return Err(HostDatasetError::TooLarge {
            bytes: json.len(),
            limit: MAX_HOST_DATASET_BYTES,
        });
    }
    let value: Value = serde_json::from_str(json)
        .map_err(|error| HostDatasetError::Malformed(error.to_string()))?;
    match value.get("schema") {
        Some(Value::String(schema)) if schema == HOST_DATASET_SCHEMA_V1 => {},
        Some(Value::String(schema)) => {
            return Err(HostDatasetError::UnknownSchema(Some(schema.clone())));
        },
        _ => return Err(HostDatasetError::UnknownSchema(None)),
    }
    known_keys(&value)?;
    let envelope: HostDatasetV1 = serde_json::from_value(value)
        .map_err(|error| HostDatasetError::Malformed(error.to_string()))?;
    check_revisions(&envelope)?;
    let identity_issues = occurrence_identity_issues(&envelope.dataset);
    if !identity_issues.is_empty() {
        return Err(HostDatasetError::OccurrenceIdentities(identity_issues));
    }
    let issues = relationship_disclosure_issues(&envelope.dataset, &envelope.relationships);
    if !issues.is_empty() {
        return Err(HostDatasetError::Relationships(issues));
    }
    Ok(envelope)
}

#[derive(Debug)]
pub struct HostProjection {
    pub projection: CompiledProjection,
    pub relationships: Vec<CompiledRelationship>,
}

impl HostDatasetV1 {
    pub fn compile(
        &self,
        compiler: &ProjectionCompiler,
        definition: &ProjectionDefinition,
    ) -> Result<HostProjection, Vec<CompileIssue>> {
        crate::projection::relations::preflight(compiler, definition, &self.relationships, None)?;
        self.routed(compiler.compile(definition, &self.dataset)?)
    }

    pub fn refresh(
        &self,
        compiler: &ProjectionCompiler,
        previous: &CompiledProjection,
        definition: &ProjectionDefinition,
    ) -> Result<HostProjection, Vec<CompileIssue>> {
        crate::projection::relations::preflight(compiler, definition, &self.relationships, None)?;
        self.routed(compiler.refresh(previous, definition, &self.dataset)?)
    }

    fn routed(
        &self,
        mut projection: CompiledProjection,
    ) -> Result<HostProjection, Vec<CompileIssue>> {
        let relationships =
            route_relationships(&mut projection, &self.dataset, &self.relationships)?;
        Ok(HostProjection {
            projection,
            relationships,
        })
    }
}

pub fn route_relationships(
    projection: &mut CompiledProjection,
    dataset: &ProjectionDataset,
    relationships: &[DisclosedRelationship],
) -> Result<Vec<CompiledRelationship>, Vec<CompileIssue>> {
    crate::projection::relations::route(projection, dataset, relationships, None)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostDatasetV2 {
    pub schema: String,
    pub revisions: Vec<HostDatasetRevisionV2>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compared_fields: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compared_relationship_fields: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostDatasetRevisionV2 {
    pub sequence: u64,
    pub revision: PublicSourceRevision,
    pub dataset: ProjectionDataset,
    pub relationships: Vec<DisclosedRelationship>,
}

impl HostDatasetV2 {
    pub fn current(&self) -> &HostDatasetRevisionV2 {
        self.revisions
            .last()
            .expect("a parsed history has at least one revision")
    }

    pub fn current_v1(&self) -> HostDatasetV1 {
        let current = self.current();
        HostDatasetV1 {
            schema: HOST_DATASET_SCHEMA_V1.to_owned(),
            dataset: current.dataset.clone(),
            relationships: current.relationships.clone(),
            revisions: self
                .revisions
                .iter()
                .map(|entry| HostDatasetRevision {
                    sequence: entry.sequence,
                    revision: entry.revision.clone(),
                })
                .collect(),
        }
    }
}

impl From<HostDatasetV1> for HostDatasetV2 {
    fn from(envelope: HostDatasetV1) -> Self {
        let sequence = envelope
            .revisions
            .last()
            .map_or(1, |latest| latest.sequence);
        Self {
            schema: HOST_DATASET_SCHEMA_V2.to_owned(),
            revisions: vec![HostDatasetRevisionV2 {
                sequence,
                revision: envelope.dataset.revision.clone(),
                dataset: envelope.dataset,
                relationships: envelope.relationships,
            }],
            compared_fields: None,
            compared_relationship_fields: None,
        }
    }
}

const ENVELOPE_KEYS: &[&str] = &["schema", "dataset", "relationships", "revisions"];
const DATASET_KEYS: &[&str] = &["source", "revision", "fields", "occurrences"];
const BINDING_KEYS: &[&str] = &["authority", "domain", "resource"];
const OCCURRENCE_KEYS: &[&str] = &["occurrence_id", "source", "values", "classes"];
const SOURCE_REF_KEYS: &[&str] = &["adapter", "id"];
const VALUE_KEYS: &[&str] = &["kind", "value"];
const RELATIONSHIP_KEYS: &[&str] = &[
    "id",
    "from_occurrence",
    "to_occurrence",
    "kind",
    "label",
    "explanation",
    "provenance",
];
const PROVENANCE_KEYS: &[&str] = &[
    "source",
    "source_revision",
    "method",
    "method_version",
    "provider",
    "evidence",
];
const REVISION_KEYS: &[&str] = &["sequence", "revision"];
const HISTORY_KEYS: &[&str] = &[
    "schema",
    "revisions",
    "compared_fields",
    "compared_relationship_fields",
];
const HISTORY_REVISION_KEYS: &[&str] = &["sequence", "revision", "dataset", "relationships"];

fn known_keys(root: &Value) -> Result<(), HostDatasetError> {
    object(root, "", ENVELOPE_KEYS)?;
    if let Some(dataset) = root.get("dataset") {
        dataset_keys(dataset, "dataset")?;
    }
    relationship_keys(root.get("relationships"), "relationships")?;
    for (index, revision) in array(root.get("revisions")) {
        object(revision, &format!("revisions[{index}]"), REVISION_KEYS)?;
    }
    Ok(())
}

fn dataset_keys(dataset: &Value, path: &str) -> Result<(), HostDatasetError> {
    object(dataset, path, DATASET_KEYS)?;
    if let Some(source) = dataset.get("source") {
        object(source, &format!("{path}.source"), BINDING_KEYS)?;
    }
    for (index, occurrence) in array(dataset.get("occurrences")) {
        let path = format!("{path}.occurrences[{index}]");
        object(occurrence, &path, OCCURRENCE_KEYS)?;
        if let Some(source) = occurrence.get("source") {
            object(source, &format!("{path}.source"), SOURCE_REF_KEYS)?;
        }
        if let Some(Value::Object(values)) = occurrence.get("values") {
            for (name, value) in values {
                object(value, &format!("{path}.values.{name}"), VALUE_KEYS)?;
            }
        }
    }
    Ok(())
}

fn relationship_keys(relationships: Option<&Value>, path: &str) -> Result<(), HostDatasetError> {
    for (index, relationship) in array(relationships) {
        let path = format!("{path}[{index}]");
        object(relationship, &path, RELATIONSHIP_KEYS)?;
        if let Some(provenance) = relationship.get("provenance") {
            let path = format!("{path}.provenance");
            object(provenance, &path, PROVENANCE_KEYS)?;
            if let Some(source) = provenance.get("source") {
                object(source, &format!("{path}.source"), BINDING_KEYS)?;
            }
            for (index, evidence) in array(provenance.get("evidence")) {
                object(
                    evidence,
                    &format!("{path}.evidence[{index}]"),
                    SOURCE_REF_KEYS,
                )?;
            }
        }
    }
    Ok(())
}

fn object(value: &Value, path: &str, keys: &[&str]) -> Result<(), HostDatasetError> {
    if let Value::Object(map) = value
        && let Some(key) = map.keys().find(|key| !keys.contains(&key.as_str()))
    {
        return Err(HostDatasetError::UnknownKey {
            path: path.to_owned(),
            key: key.clone(),
        });
    }
    Ok(())
}

fn array(value: Option<&Value>) -> impl Iterator<Item = (usize, &Value)> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
}

#[cfg(test)]
#[path = "host_dataset_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "host_dataset_v2_tests.rs"]
mod v2_tests;

#[path = "host_dataset/history.rs"]
mod history;

pub use history::parse_host_history;

pub use history::occurrence_identity_issues;

use history::check_revisions;
