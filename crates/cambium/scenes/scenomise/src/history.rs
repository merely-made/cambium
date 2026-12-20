use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use sceno::SourceRef;
use serde::{Deserialize, Serialize};

use crate::host_dataset::{HostDatasetRevisionV2, HostDatasetV2, occurrence_identity_issues};
use crate::projection::{CompileIssue, DisclosedRelationship, ProjectionDataset, ProjectionValue};
use scenograph::PublicSourceRevision;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Added,
    Updated,
    Stable,
    Removed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ComparedFields {
    #[default]
    All,
    Only(BTreeSet<String>),
}

impl ComparedFields {
    pub fn of(history: &HostDatasetV2) -> Self {
        match &history.compared_fields {
            Some(fields) => Self::Only(fields.iter().cloned().collect()),
            None => Self::All,
        }
    }

    fn compares(&self, field: &str) -> bool {
        match self {
            Self::All => true,
            Self::Only(fields) => fields.contains(field),
        }
    }
}

pub const RELATIONSHIP_FIELDS: &[&str] = &[
    "endpoints",
    "kind",
    "label",
    "explanation",
    "provenance.method",
    "provenance.method_version",
    "provenance.provider",
    "provenance.evidence",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    pub fields: ComparedFields,
    pub relationship_fields: ComparedFields,
}

impl Comparison {
    pub fn of(history: &HostDatasetV2) -> Self {
        Self {
            fields: ComparedFields::of(history),
            relationship_fields: match &history.compared_relationship_fields {
                Some(parts) => ComparedFields::Only(parts.iter().cloned().collect()),
                None => ComparedFields::All,
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RevisionView<'a> {
    pub dataset: &'a ProjectionDataset,
    pub relationships: &'a [DisclosedRelationship],
}

impl<'a> From<&'a HostDatasetRevisionV2> for RevisionView<'a> {
    fn from(entry: &'a HostDatasetRevisionV2) -> Self {
        Self {
            dataset: &entry.dataset,
            relationships: &entry.relationships,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OccurrenceChange {
    pub occurrence_id: String,
    pub source: SourceRef,
    pub change: Change,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub relationships_differ: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipChange {
    pub id: String,
    pub from_occurrence: String,
    pub to_occurrence: String,
    pub change: Change,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RevisionChanges {
    pub previous: Option<PublicSourceRevision>,
    pub current: PublicSourceRevision,
    pub occurrences: Vec<OccurrenceChange>,
    pub relationships: Vec<RelationshipChange>,
}

impl RevisionChanges {
    pub fn occurrence(&self, id: &str) -> Option<Change> {
        self.occurrences
            .iter()
            .find(|entry| entry.occurrence_id == id)
            .map(|entry| entry.change)
    }

    pub fn counts(&self) -> BTreeMap<Change, usize> {
        let mut counts = BTreeMap::new();
        for entry in &self.occurrences {
            *counts.entry(entry.change).or_default() += 1;
        }
        counts
    }
}

pub fn classify_revisions(
    previous: Option<RevisionView<'_>>,
    current: RevisionView<'_>,
    comparison: &Comparison,
) -> Result<RevisionChanges, Vec<CompileIssue>> {
    let mut identity_issues = Vec::new();
    if let Some(previous) = previous {
        identity_issues.extend(
            occurrence_identity_issues(previous.dataset)
                .into_iter()
                .map(|issue| CompileIssue {
                    field: format!("previous.{}", issue.field),
                    message: issue.message,
                }),
        );
    }
    identity_issues.extend(
        occurrence_identity_issues(current.dataset)
            .into_iter()
            .map(|issue| CompileIssue {
                field: format!("current.{}", issue.field),
                message: issue.message,
            }),
    );
    if !identity_issues.is_empty() {
        return Err(identity_issues);
    }

    let fields = &comparison.fields;
    let signature = |relationship: &DisclosedRelationship| {
        signature(relationship, &comparison.relationship_fields)
    };
    let before = previous
        .map(|view| {
            view.dataset
                .occurrences
                .iter()
                .map(|occurrence| (occurrence.occurrence_id.as_str(), occurrence))
                .collect::<HashMap<_, _>>()
        })
        .unwrap_or_default();
    let before_incident = incident(previous.map_or(&[], |view| view.relationships), &signature);
    let after_incident = incident(current.relationships, &signature);
    let current_ids = current
        .dataset
        .occurrences
        .iter()
        .map(|occurrence| occurrence.occurrence_id.as_str())
        .collect::<HashSet<_>>();

    let mut occurrences = Vec::new();
    for occurrence in &current.dataset.occurrences {
        let id = occurrence.occurrence_id.as_str();
        let Some(prior) = before.get(id) else {
            occurrences.push(OccurrenceChange {
                occurrence_id: id.to_owned(),
                source: occurrence.source.clone(),
                change: Change::Added,
                fields: Vec::new(),
                relationships_differ: false,
            });
            continue;
        };
        let changed = changed_fields(&prior.values, &occurrence.values, fields);
        let relationships_differ = before_incident.get(id) != after_incident.get(id);
        let change = if changed.is_empty() && !relationships_differ {
            Change::Stable
        } else {
            Change::Updated
        };
        occurrences.push(OccurrenceChange {
            occurrence_id: id.to_owned(),
            source: occurrence.source.clone(),
            change,
            fields: changed,
            relationships_differ,
        });
    }
    if let Some(previous) = previous {
        occurrences.extend(
            previous
                .dataset
                .occurrences
                .iter()
                .filter(|occurrence| !current_ids.contains(occurrence.occurrence_id.as_str()))
                .map(|occurrence| OccurrenceChange {
                    occurrence_id: occurrence.occurrence_id.clone(),
                    source: occurrence.source.clone(),
                    change: Change::Removed,
                    fields: Vec::new(),
                    relationships_differ: false,
                }),
        );
    }

    let before_relationships = previous
        .map(|view| {
            view.relationships
                .iter()
                .map(|relationship| (relationship.id.as_str(), relationship))
                .collect::<HashMap<_, _>>()
        })
        .unwrap_or_default();
    let mut relationships = current
        .relationships
        .iter()
        .map(|relationship| RelationshipChange {
            id: relationship.id.clone(),
            from_occurrence: relationship.from_occurrence.clone(),
            to_occurrence: relationship.to_occurrence.clone(),
            change: match before_relationships.get(relationship.id.as_str()) {
                None => Change::Added,
                Some(prior) if signature(prior) != signature(relationship) => Change::Updated,
                Some(_) => Change::Stable,
            },
        })
        .collect::<Vec<_>>();
    if let Some(previous) = previous {
        let current_relationships = current
            .relationships
            .iter()
            .map(|relationship| relationship.id.as_str())
            .collect::<HashSet<_>>();
        relationships.extend(
            previous
                .relationships
                .iter()
                .filter(|relationship| {
                    !current_relationships.contains(relationship.id.as_str())
                        && current_ids.contains(relationship.from_occurrence.as_str())
                        && current_ids.contains(relationship.to_occurrence.as_str())
                })
                .map(|relationship| RelationshipChange {
                    id: relationship.id.clone(),
                    from_occurrence: relationship.from_occurrence.clone(),
                    to_occurrence: relationship.to_occurrence.clone(),
                    change: Change::Removed,
                }),
        );
    }

    Ok(RevisionChanges {
        previous: previous.map(|view| view.dataset.revision.clone()),
        current: current.dataset.revision.clone(),
        occurrences,
        relationships,
    })
}

impl HostDatasetV2 {
    pub fn changes(&self) -> RevisionChanges {
        self.changes_at(self.revisions.len() - 1)
            .expect("a parsed history has a current revision")
    }

    pub fn changes_at(&self, index: usize) -> Option<RevisionChanges> {
        let current = self.revisions.get(index)?;
        let previous = index
            .checked_sub(1)
            .and_then(|previous| self.revisions.get(previous));
        classify_revisions(
            previous.map(RevisionView::from),
            current.into(),
            &Comparison::of(self),
        )
        .ok()
    }
}

fn changed_fields(
    before: &BTreeMap<String, ProjectionValue>,
    after: &BTreeMap<String, ProjectionValue>,
    fields: &ComparedFields,
) -> Vec<String> {
    before
        .keys()
        .chain(after.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|field| fields.compares(field) && before.get(*field) != after.get(*field))
        .cloned()
        .collect()
}

fn signature(relationship: &DisclosedRelationship, parts: &ComparedFields) -> String {
    let provenance = &relationship.provenance;
    let evidence = provenance
        .evidence
        .iter()
        .map(|source| format!("{}\u{1f}{}", source.adapter, source.id))
        .collect::<Vec<_>>()
        .join("\u{1e}");
    let endpoints = format!(
        "{}\u{1f}{}",
        relationship.from_occurrence, relationship.to_occurrence
    );
    let version = provenance.method_version.to_string();
    let mut signature = relationship.id.clone();
    for (part, value) in [
        ("endpoints", endpoints.as_str()),
        ("kind", &relationship.kind),
        ("label", &relationship.label),
        ("explanation", &relationship.explanation),
        ("provenance.method", &provenance.method),
        ("provenance.method_version", &version),
        ("provenance.provider", &provenance.provider),
        ("provenance.evidence", &evidence),
    ] {
        signature.push_str("\u{1f}\u{1f}");
        if parts.compares(part) {
            signature.push_str(value);
        }
    }
    signature
}

fn incident<'a>(
    relationships: &'a [DisclosedRelationship],
    signature: &impl Fn(&DisclosedRelationship) -> String,
) -> HashMap<&'a str, Vec<String>> {
    let mut by_occurrence = HashMap::<&str, Vec<String>>::new();
    for relationship in relationships {
        let signature = signature(relationship);
        for end in [&relationship.from_occurrence, &relationship.to_occurrence] {
            by_occurrence
                .entry(end.as_str())
                .or_default()
                .push(signature.clone());
        }
    }
    for signatures in by_occurrence.values_mut() {
        signatures.sort();
    }
    by_occurrence
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
