use serde::{Deserialize, Serialize};

use crate::{PublicSourceRevision, SourceBinding};

pub use sceno::{LinkKey, LinkMarks, LinkStratum};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LinkSource {
    Available {
        binding: SourceBinding,
        revision: LinkSourceRevision,
    },
    Unavailable {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LinkSourceRevision {
    Available { revision: PublicSourceRevision },
    Unavailable { reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "value")]
pub enum LinkGraphScope {
    Default,
    Source,
    User,
    Agent,
    Moot,
    Custom(String),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LinkEndpoint {
    pub id: String,
    pub address: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkAssertion {
    pub id: String,
    pub predicate: String,
    pub recognized_kind: Option<String>,
    pub label: Option<String>,
    pub scope: LinkGraphScope,
    pub asserter: Option<String>,
    #[serde(default)]
    pub first_asserted_ms: Option<u64>,
    pub asserted_at_ms: Option<u64>,
    #[serde(default)]
    pub withdrawn: Option<LinkWithdrawal>,
    #[serde(default)]
    pub basis: LinkAssertionBasis,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkWithdrawal {
    pub at_ms: Option<u64>,
    pub by: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkAssertionBasis {
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub method: Option<LinkAssertionMethod>,
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkAssertionMethod {
    pub iri: String,
    pub version: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkLegacyFamily {
    pub family: String,
    pub data: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkLegacyMember {
    pub family: String,
    pub sub_kind: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkBucket {
    pub displayed_from: String,
    pub displayed_to: String,
    pub source_from: LinkEndpoint,
    pub source_to: LinkEndpoint,
    pub assertions: Vec<LinkAssertion>,
    pub legacy_members: Vec<LinkLegacyMember>,
    pub legacy_summaries: Vec<LinkLegacyFamily>,
}

impl LinkBucket {
    pub fn unrepresented_legacy_summaries(
        &self,
    ) -> impl Iterator<Item = (usize, &LinkLegacyFamily)> {
        self.legacy_summaries
            .iter()
            .enumerate()
            .filter(|(_, summary)| {
                !self
                    .legacy_members
                    .iter()
                    .any(|member| member.family == summary.family)
            })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkReading {
    pub key: LinkKey,
    pub buckets: Vec<LinkBucket>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LinkRestSummary {
    pub marks: LinkMarks,
    pub strength: f32,
    pub held_assertions: usize,
    pub legacy_members: usize,
}

impl LinkReading {
    pub fn rest_summary(&self, displayed_from: &str, displayed_to: &str) -> LinkRestSummary {
        let mut summary = LinkRestSummary::default();
        let mut supports = false;
        let mut contradicts = false;
        let mut seen = std::collections::BTreeSet::new();
        for bucket in &self.buckets {
            let forward =
                bucket.displayed_from == displayed_from && bucket.displayed_to == displayed_to;
            let reverse =
                bucket.displayed_from == displayed_to && bucket.displayed_to == displayed_from;
            if !forward && !reverse {
                continue;
            }
            let mut eligible = false;
            for assertion in bucket.assertions.iter().filter(|a| a.withdrawn.is_none()) {
                eligible = true;
                supports |= assertion.predicate == "https://mere.computer/ns/rel#supports";
                contradicts |= assertion.predicate == "https://mere.computer/ns/rel#contradicts";
                if seen.insert((
                    assertion.id.clone(),
                    serde_json::to_string(&assertion.scope).expect("scope serializes"),
                )) {
                    summary.held_assertions += 1;
                }
            }
            for member in &bucket.legacy_members {
                eligible = true;
                summary.legacy_members += 1;
                supports |=
                    member.family == "Semantic" && member.sub_kind.as_deref() == Some("Supports");
                contradicts |= member.family == "Semantic"
                    && member.sub_kind.as_deref() == Some("Contradicts");
            }
            summary.marks.forward |= eligible && forward;
            summary.marks.reverse |= eligible && reverse && !forward;
        }
        summary.marks.opposed = supports && contradicts;
        summary.strength = (summary.held_assertions + summary.legacy_members) as f32;
        summary
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkPairReading {
    pub source: LinkSource,
    pub links: Vec<LinkReading>,
    pub coverage: LinkCoverage,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "config")]
pub enum OpenedLinkLayout {
    List {
        group_by: LinkListGroup,
        stack: sceno::Stack,
    },
    Timeline {
        lane_by: LinkTimelineLane,
        timeline: sceno::Timeline,
    },
}

impl OpenedLinkLayout {
    pub fn default_for(reading: &LinkPairReading) -> Self {
        let mut dated = 0usize;
        let mut members = 0usize;
        for link in &reading.links {
            for bucket in &link.buckets {
                for assertion in &bucket.assertions {
                    members += 1;
                    dated += usize::from(assertion.first_asserted_ms.is_some());
                }
                members +=
                    bucket.legacy_members.len() + bucket.unrepresented_legacy_summaries().count();
            }
        }
        if dated > members / 2 {
            Self::Timeline {
                lane_by: LinkTimelineLane::Family,
                timeline: sceno::Timeline::default(),
            }
        } else {
            Self::List {
                group_by: LinkListGroup::Family,
                stack: sceno::Stack::default(),
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkListGroup {
    Family,
    Source,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkTimelineLane {
    Family,
    Asserter,
    Direction,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenedLinkOptions {
    pub now_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenedLinkEntryRef {
    pub link_index: usize,
    pub bucket_index: usize,
    pub member: OpenedLinkMemberRef,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "index")]
pub enum OpenedLinkMemberRef {
    Assertion(usize),
    LegacyMember(usize),
    LegacySummary(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OpenedLinkMember<'a> {
    Assertion(&'a LinkAssertion),
    LegacyMember(&'a LinkLegacyMember),
    LegacySummary(&'a LinkLegacyFamily),
}

impl OpenedLinkEntryRef {
    pub fn resolve<'a>(&self, reading: &'a LinkPairReading) -> Option<OpenedLinkMember<'a>> {
        let bucket = reading
            .links
            .get(self.link_index)?
            .buckets
            .get(self.bucket_index)?;
        match self.member {
            OpenedLinkMemberRef::Assertion(index) => bucket
                .assertions
                .get(index)
                .map(OpenedLinkMember::Assertion),
            OpenedLinkMemberRef::LegacyMember(index) => bucket
                .legacy_members
                .get(index)
                .map(OpenedLinkMember::LegacyMember),
            OpenedLinkMemberRef::LegacySummary(index) => bucket
                .legacy_summaries
                .get(index)
                .map(OpenedLinkMember::LegacySummary),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "at_ms")]
pub enum LinkSpanEnd {
    WithdrawalAt(u64),
    WithdrawalTimeUnknown,
    OpenAt(u64),
    OpenTimeUnknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkSpanGeometry {
    pub start_ms: u64,
    pub end: LinkSpanEnd,
    pub x_start: f32,
    pub x_end: Option<f32>,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkCoverageLayer {
    Possession,
    Residency,
    Disclosure,
    Synchronization,
    Projection,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkCoverageLimit {
    pub layer: LinkCoverageLayer,
    pub reason: String,
    pub resources: Vec<String>,
    pub surfaces: Vec<String>,
    pub count: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkCoverage {
    pub limits: Vec<LinkCoverageLimit>,
}

#[cfg(test)]
#[path = "link/tests.rs"]
mod tests;
