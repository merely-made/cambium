use std::collections::{BTreeMap, HashMap, HashSet};

use sceno::{
    Arrangement as ScenoArrangement, AxisValue, Footprint, InstanceId, Placement, Score, ScoreItem,
    Size2, SourceRef, Vec2,
};
use serde::{Deserialize, Serialize};

use crate::catalog::{ChannelUse, Family, Measure, OptionIssue};
use crate::host_dataset::occurrence_identity_issues;
use crate::registry::SolverRegistry;

pub use scenograph::relationship::{
    AUTHORED_ORDER_FACET, EXPLAINED_RELATIONSHIPS_FACET, OCCURRENCE_LABELS_FACET, RecipeEdit,
    RelationshipRecipe, RelationshipRecipeDraft, RelationshipRequirements, RelationshipSnapshot,
    relationship_recipe,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelationshipDataset {
    pub dataset: ProjectionDataset,
    pub facets: std::collections::BTreeSet<String>,
    pub relationships: Vec<DisclosedRelationship>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelationshipProvenance {
    pub source: SourceBinding,
    pub source_revision: PublicSourceRevision,
    pub method: String,
    pub method_version: u32,
    pub provider: String,
    pub evidence: Vec<SourceRef>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisclosedRelationship {
    pub id: String,
    pub from_occurrence: String,
    pub to_occurrence: String,
    pub kind: String,
    pub label: String,
    pub explanation: String,
    pub provenance: RelationshipProvenance,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompiledRelationship {
    pub disclosure: DisclosedRelationship,
    pub from: InstanceId,
    pub to: InstanceId,
}

#[derive(Debug)]
pub struct CompiledRelationshipProjection {
    pub projection: CompiledProjection,
    pub relationships: Vec<CompiledRelationship>,
    pub selected_relationship: Option<String>,
}

#[derive(Clone, Debug)]
pub struct RelationshipCompileLimits {
    pub max_occurrences: usize,
    pub max_relationships: usize,
    pub max_fields: usize,
    pub max_inputs: usize,
    pub max_text_bytes: usize,
    pub max_total_text_bytes: usize,
}
impl Default for RelationshipCompileLimits {
    fn default() -> Self {
        Self {
            max_occurrences: 256,
            max_relationships: 512,
            max_fields: 32,
            max_inputs: 16,
            max_text_bytes: 16 * 1024,
            max_total_text_bytes: 512 * 1024,
        }
    }
}

#[cfg(test)]
#[path = "projection_relationship_tests.rs"]
mod relationship_tests;

#[cfg(test)]
#[path = "projection_catalog_tests.rs"]
mod catalog_tests;

#[cfg(test)]
#[path = "projection_field_type_tests.rs"]
mod field_type_tests;

use scenograph::presentation::{
    Extent, GraphRepresentationRegistry, NodeMark, RepresentationState,
    default_graph_representation_registry,
};
use scenograph::{Channel, ProjectionDefinition, PublicSourceRevision, SourceBinding};

pub const GRID_ARRANGEMENT_ID: &str = "grid.default";
pub const SCATTER_ARRANGEMENT_ID: &str = "scatter.default";
const COORDINATES_DIRECTION: &str = "coordinates";
const NODES_READING_ID: &str = "nodes";
pub const CANVAS_REALIZATION_ID: &str = "canvas";
pub const TABLE_REALIZATION_ID: &str = "table";

pub use scenograph::dataset::{
    ProjectionDataset, ProjectionFieldType, ProjectionOccurrence, ProjectionValue,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemSizes {
    pub card: Size2,
}

impl ItemSizes {
    fn representation_state(self) -> RepresentationState {
        RepresentationState {
            screen_width: self.card.w,
            screen_height: self.card.h,
            zoom_level: 1.0,
            recency: 1.0,
            focused: false,
        }
    }
}

#[derive(Debug)]
pub struct ProjectionCompiler {
    sizes: ItemSizes,
    registry: SolverRegistry,
    mark: NodeMark,
    class_registry: Option<GraphRepresentationRegistry>,
    viewers: scenograph::ViewerCatalog,
    presentation: scenograph::presentation::RuleSet,
}

impl ProjectionCompiler {
    pub fn new(sizes: ItemSizes) -> Self {
        Self::with_registry(sizes, SolverRegistry::new())
    }

    pub fn with_registry(sizes: ItemSizes, registry: SolverRegistry) -> Self {
        let class_registry = default_graph_representation_registry();
        Self {
            sizes,
            registry,
            mark: class_registry
                .fallback
                .mark(sizes.representation_state(), None),
            class_registry: Some(class_registry),
            viewers: scenograph::ViewerCatalog::built_in(),
            presentation: scenograph::presentation::RuleSet::default(),
        }
    }

    pub fn with_mark(mut self, mark: NodeMark) -> Self {
        self.mark = mark;
        self.class_registry = None;
        self
    }

    pub fn with_presentation(mut self, rules: scenograph::presentation::RuleSet) -> Self {
        self.presentation = rules;
        self
    }

    pub fn with_viewers(mut self, viewers: scenograph::ViewerCatalog) -> Self {
        self.viewers = viewers;
        self
    }

    pub fn sizes(&self) -> ItemSizes {
        self.sizes
    }

    pub fn mark(&self) -> &NodeMark {
        &self.mark
    }

    pub fn registry(&self) -> &SolverRegistry {
        &self.registry
    }

    pub fn compile(
        &self,
        definition: &ProjectionDefinition,
        dataset: &ProjectionDataset,
    ) -> Result<CompiledProjection, Vec<CompileIssue>> {
        compile_inner(self, definition, dataset, None, None, None)
    }

    pub fn reading_order(
        &self,
        definition: &ProjectionDefinition,
        dataset: &ProjectionDataset,
    ) -> Result<Vec<usize>, Vec<CompileIssue>> {
        Ok(self.table_reading(definition, dataset)?.rows)
    }

    pub fn table_reading(
        &self,
        definition: &ProjectionDefinition,
        dataset: &ProjectionDataset,
    ) -> Result<TableReading, Vec<CompileIssue>> {
        let issues = fields::sort_issues(self, definition, dataset);
        if !issues.is_empty() {
            return Err(issues);
        }
        let x_field =
            validation::field_name(&definition.encoding.x, "encoding.x").ok_or_else(|| {
                vec![CompileIssue::new(
                    "encoding.x",
                    "an ordered reading needs an x field",
                )]
            })?;
        Ok(compilation::table_reading(definition, dataset, x_field))
    }

    pub fn refresh(
        &self,
        previous: &CompiledProjection,
        definition: &ProjectionDefinition,
        dataset: &ProjectionDataset,
    ) -> Result<CompiledProjection, Vec<CompileIssue>> {
        compile_inner(self, definition, dataset, None, Some(previous), None)
    }

    pub fn compile_with_partition_focus(
        &self,
        definition: &ProjectionDefinition,
        dataset: &ProjectionDataset,
        previous: Option<&CompiledProjection>,
        group: Option<&str>,
    ) -> Result<CompiledProjection, Vec<CompileIssue>> {
        compile_inner(self, definition, dataset, None, previous, group)
    }

    pub fn compile_snapshot(
        &self,
        snapshot: &ProjectionSnapshot,
        dataset: &ProjectionDataset,
    ) -> Result<CompiledProjection, Vec<CompileIssue>> {
        compile_inner(
            self,
            &snapshot.definition,
            dataset,
            snapshot.selected_occurrence.as_deref(),
            None,
            None,
        )
    }

    pub fn compile_relationship_snapshot(
        &self,
        snapshot: &RelationshipSnapshot,
        disclosed: &RelationshipDataset,
    ) -> Result<CompiledRelationshipProjection, Vec<CompileIssue>> {
        self.compile_relationship_snapshot_with_limits(
            snapshot,
            disclosed,
            &RelationshipCompileLimits::default(),
        )
    }

    pub fn compile_relationship_snapshot_with_limits(
        &self,
        snapshot: &RelationshipSnapshot,
        disclosed: &RelationshipDataset,
        limits: &RelationshipCompileLimits,
    ) -> Result<CompiledRelationshipProjection, Vec<CompileIssue>> {
        relationship_snapshot(self, snapshot, disclosed, limits)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompileIssue {
    pub field: String,
    pub message: String,
}

impl CompileIssue {
    pub(crate) fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug)]
pub struct CompiledProjection {
    pub marks: scenograph::MarkSlots,
    pub relation_marks: BTreeMap<String, scenograph::ResolvedMarks>,
    pub(crate) base_scene: sceno::Scene,
    pub(crate) relation_rules: scenograph::presentation::RuleSet,
    pub(crate) placed_forms: Vec<sceno::RelationForm>,
    pub(crate) relation_registry: SolverRegistry,
    pub node_marks: HashMap<InstanceId, scenograph::ResolvedMarks>,
    pub score: Score,
    pub scene: sceno::Scene,
    pub labels: HashMap<InstanceId, String>,
    pub occurrence_by_instance: HashMap<InstanceId, String>,
    pub instance_by_occurrence: BTreeMap<String, InstanceId>,
    pub selected: Option<InstanceId>,
    partition_focus: Option<String>,
    pub placement_reused: bool,
}

impl CompiledProjection {
    pub fn partition_focus(&self) -> Option<&str> {
        self.partition_focus.as_deref()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectionSnapshot {
    pub definition: ProjectionDefinition,
    pub selected_occurrence: Option<String>,
}

enum Target {
    Builtin(Family),
    Custom(String),
}

impl Target {
    fn channels(&self) -> Option<ChannelUse> {
        match self {
            Self::Builtin(family) => Some(family.channels()),
            Self::Custom(_) => None,
        }
    }

    fn extent(&self) -> Extent {
        match self {
            Self::Builtin(family) => family.extent(),
            Self::Custom(_) => Extent::Measured,
        }
    }

    fn default_mark(&self) -> Option<NodeMark> {
        match self {
            Self::Builtin(family) => family.default_mark(),
            Self::Custom(_) => None,
        }
    }
}

fn resolve_target(
    compiler: &ProjectionCompiler,
    definition: &ProjectionDefinition,
) -> Option<Target> {
    let kind = definition.arrangement.kind.as_str();
    Family::resolve(kind).map(Target::Builtin).or_else(|| {
        compiler
            .registry
            .resolve(kind)
            .map(|_| Target::Custom(kind.to_owned()))
    })
}

const ANY_FIELD_TYPE: &[ProjectionFieldType] = &ProjectionFieldType::ALL;

pub(crate) fn stable_generation(dataset: &ProjectionDataset) -> u64 {
    let mut value = 0xcbf2_9ce4_8422_2325u64;
    for byte in dataset.revision.bytes().chain([0]) {
        value ^= u64::from(byte);
        value = value.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let mut ids: Vec<_> = dataset
        .occurrences
        .iter()
        .map(|occurrence| occurrence.occurrence_id.as_bytes())
        .collect();
    ids.sort();
    for id in ids {
        for byte in id.iter().copied().chain([0]) {
            value ^= u64::from(byte);
            value = value.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    value
}

#[path = "projection/relationships.rs"]
mod relationships;

use relationships::relationship_snapshot;

pub(crate) use relationships::relationship_disclosure_issues;

#[path = "projection/validation.rs"]
mod validation;

use validation::card_issue;

use validation::validation_issues;

use validation::field_name;

use validation::number;

#[path = "projection/compilation.rs"]
mod compilation;
pub use compilation::TableReading;

#[path = "projection/fields.rs"]
mod fields;
mod marks;
pub(crate) mod relations;

use compilation::compile_inner;

use compilation::option_issues;

use compilation::dense_rank_key;
