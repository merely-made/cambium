#![cfg_attr(doctest, doc = include_str!("../tests/doctests.md"))]
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub mod attention;
pub mod contexts;
pub mod dataset;
pub mod dynamics;
pub mod fields;
pub mod filter;
pub mod group;
pub mod marks;
pub use dynamics::{DYNAMICS_SLOT_VERSION, DynamicsSlot, DynamicsVariant};
pub use fields::{FieldSpec, ViewerCatalog};
pub use marks::{FieldForm, MarkSlots, ResolvedMarks};
pub mod link;
pub mod options;
pub mod presentation;
pub mod relationship;
pub mod seed;
pub mod sort;
pub use sort::SortKey;
pub mod suggestion;
pub mod swatch;
pub mod table;
pub mod temporal;
#[cfg(feature = "toml")]
mod toml_io;

pub const PROJECTION_DEFINITION_VERSION: u16 = 1;

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PublicSourceRevision(String);

impl PublicSourceRevision {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn bytes(&self) -> std::str::Bytes<'_> {
        self.0.bytes()
    }
}

impl From<String> for PublicSourceRevision {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<&str> for PublicSourceRevision {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl std::fmt::Display for PublicSourceRevision {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RevisionEvidence {
    #[default]
    PublicGeneration,
    RuntimeVerified,
}

impl RevisionEvidence {
    fn is_public_generation(&self) -> bool {
        matches!(self, Self::PublicGeneration)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct SourceBinding {
    pub authority: String,
    pub domain: String,
    pub resource: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub kind: String,
    pub key: String,
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sort: Vec<SortKey>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filter: Vec<filter::Condition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group: Vec<SortKey>,
}

impl Default for Reading {
    fn default() -> Self {
        Self {
            kind: "nodes".into(),
            key: String::new(),
            value: None,
            sort: Vec::new(),
            filter: Vec::new(),
            group: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "value")]
pub enum Channel {
    Field(String),
    Constant(String),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Encoding {
    pub x: Channel,
    pub y: Channel,
    pub color: Option<Channel>,
    pub label: Option<Channel>,
}

impl Default for Encoding {
    fn default() -> Self {
        Self {
            x: Channel::Field(String::new()),
            y: Channel::Field(String::new()),
            color: None,
            label: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Arrangement {
    pub kind: String,
    pub direction: String,
    pub spacing: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, String>,
}

impl Default for Arrangement {
    fn default() -> Self {
        Self {
            kind: "grid".into(),
            direction: "horizontal".into(),
            spacing: 16,
            options: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Interaction {
    pub selection: SelectionMode,
    pub pan: bool,
    pub zoom: bool,
}

impl Default for Interaction {
    fn default() -> Self {
        Self {
            selection: SelectionMode::Single,
            pan: true,
            zoom: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionMode {
    None,
    Single,
    Multiple,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Appearance {
    pub realization: String,
    pub title: String,
    pub theme: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Provenance {
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_revision: Option<PublicSourceRevision>,
    #[serde(
        default,
        skip_serializing_if = "RevisionEvidence::is_public_generation"
    )]
    pub revision_evidence: RevisionEvidence,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectionDraft {
    pub version: u16,
    pub id: String,
    pub label: String,
    pub source: SourceBinding,
    pub reading: Reading,
    pub encoding: Encoding,
    pub arrangement: Arrangement,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<Frame>,
    #[serde(default, skip_serializing_if = "MarkSlots::is_empty")]
    pub marks: MarkSlots,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamics: Option<DynamicsSlot>,
    pub interaction: Interaction,
    pub appearance: Appearance,
    pub provenance: Provenance,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectionDefinition {
    pub version: u16,
    pub id: String,
    pub label: String,
    pub source: SourceBinding,
    pub reading: Reading,
    pub encoding: Encoding,
    pub arrangement: Arrangement,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<Frame>,
    #[serde(default, skip_serializing_if = "MarkSlots::is_empty")]
    pub marks: MarkSlots,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamics: Option<DynamicsSlot>,
    pub interaction: Interaction,
    pub appearance: Appearance,
    pub provenance: Provenance,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ProjectionInputBinding {
    pub source: SourceBinding,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expects_generation: Option<PublicSourceRevision>,
    #[serde(
        default,
        skip_serializing_if = "RevisionEvidence::is_public_generation"
    )]
    pub revision_evidence: RevisionEvidence,
}

pub struct RuntimeSourceBinding<W> {
    source: SourceBinding,
    witness: W,
}

impl<W> RuntimeSourceBinding<W> {
    pub fn new(source: SourceBinding, witness: W) -> Self {
        Self { source, witness }
    }

    pub fn source(&self) -> &SourceBinding {
        &self.source
    }

    pub fn with_witness<R>(&self, verifier: impl FnOnce(&W) -> R) -> R {
        verifier(&self.witness)
    }
}

pub struct RuntimeProjectionBinding<W> {
    definition: ProjectionDefinition,
    source: RuntimeSourceBinding<W>,
}

impl<W> RuntimeProjectionBinding<W> {
    pub fn definition(&self) -> &ProjectionDefinition {
        &self.definition
    }

    pub fn into_recorded_definition(self) -> ProjectionDefinition {
        self.definition
    }

    pub fn source(&self) -> &SourceBinding {
        self.source.source()
    }

    pub fn with_witness<R>(&self, verifier: impl FnOnce(&W) -> R) -> R {
        self.source.with_witness(verifier)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuthoredProjectionDefinition {
    pub version: u16,
    pub id: String,
    pub label: String,
    pub sources: BTreeMap<String, ProjectionInputBinding>,
    pub reading: Reading,
    pub encoding: Encoding,
    pub arrangement: Arrangement,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<Frame>,
    #[serde(default, skip_serializing_if = "MarkSlots::is_empty")]
    pub marks: MarkSlots,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamics: Option<DynamicsSlot>,
    pub interaction: Interaction,
    pub appearance: Appearance,
    pub provenance: Provenance,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ProjectionVariant {
    pub definition_id: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub arrangement_options: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamics: Option<DynamicsVariant>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuthoredDefinitionError {
    Invalid(Vec<ValidationIssue>),
    UnknownSource(String),
    EmptyExpectedGeneration(String),
    VariantForAnotherDefinition(String),
    EmptyVariantId,
    Dynamics(String),
    EmptyArrangementOption(String),
    RuntimeSourceMismatch(String),
    RuntimeBindingRequiresWitness(String),
    RuntimeEvidenceRequired(String),
    RuntimeBindingHasPublicGeneration(String),
}

impl Default for ProjectionDraft {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for AuthoredDefinitionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(_) => write!(formatter, "the authored definition is invalid"),
            Self::UnknownSource(source) => write!(formatter, "unknown source binding {source:?}"),
            Self::EmptyExpectedGeneration(source) => {
                write!(
                    formatter,
                    "source binding {source:?} has no expected generation"
                )
            },
            Self::VariantForAnotherDefinition(definition) => {
                write!(
                    formatter,
                    "variant belongs to another definition {definition:?}"
                )
            },
            Self::Dynamics(error) => write!(formatter, "{error}"),
            Self::EmptyVariantId => write!(formatter, "variant id is required"),
            Self::EmptyArrangementOption(option) => {
                write!(formatter, "arrangement option {option:?} is invalid")
            },
            Self::RuntimeSourceMismatch(source) => {
                write!(
                    formatter,
                    "runtime source does not match binding {source:?}"
                )
            },
            Self::RuntimeBindingRequiresWitness(source) => write!(
                formatter,
                "runtime-verified binding {source:?} requires a runtime witness"
            ),
            Self::RuntimeEvidenceRequired(source) => write!(
                formatter,
                "binding {source:?} requires a public generation, not a runtime witness"
            ),
            Self::RuntimeBindingHasPublicGeneration(source) => write!(
                formatter,
                "runtime-verified binding {source:?} cannot contain a public generation"
            ),
        }
    }
}

impl std::error::Error for AuthoredDefinitionError {}

impl ProjectionDefinition {
    pub fn to_json_bytes(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }
}

fn required(issues: &mut Vec<ValidationIssue>, field: &str, value: &str, message: &str) {
    if value.trim().is_empty() {
        issues.push(ValidationIssue::error(field, message));
    }
}

fn channel_required(issues: &mut Vec<ValidationIssue>, field: &str, channel: &Channel) {
    let value = match channel {
        Channel::Field(value) | Channel::Constant(value) => value,
    };
    required(issues, field, value, "an encoding channel is required");
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub field: String,
    pub message: String,
    pub severity: ValidationSeverity,
}

impl ValidationIssue {
    fn error(field: &str, message: &str) -> Self {
        Self {
            field: field.to_string(),
            message: message.to_string(),
            severity: ValidationSeverity::Error,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationSeverity {
    Error,
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[path = "draft.rs"]
mod draft;

#[path = "authored.rs"]
mod authored;

pub use sceno::{Frame, FrameKind};

#[cfg(test)]
mod frame_tests;
