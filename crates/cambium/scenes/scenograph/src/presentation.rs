use std::collections::{BTreeMap, BTreeSet};

#[cfg(feature = "editor")]
pub mod editor;

use sceno::Representation;
use serde::{Deserialize, Serialize};

pub const PRESENTATION_RULE_VERSION: u16 = 1;
const MAX_RULES: usize = 256;
const MAX_CONDITIONS: usize = 256;
const MAX_DEPTH: usize = 32;
const MAX_SCRIPT_BYTES: usize = 4096;

#[cfg(feature = "scripts")]
mod scripts;
#[cfg(feature = "scripts")]
pub use scripts::SCRIPT_STEP_BUDGET;

#[cfg(not(feature = "scripts"))]
mod scripts {
    use super::Context;

    pub(super) type Engine<'a> = Option<&'a mut ()>;

    pub(super) fn bind(_: &mut Engine<'_>, _: &Context, _: bool) -> Result<(), String> {
        Ok(())
    }

    pub(super) fn run(_: &str, _: &mut Engine<'_>) -> Result<(bool, String), String> {
        Err("script: no script engine".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrimitiveKind {
    Node,
    Relation,
    Field,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub kind: PrimitiveKind,
    #[serde(default)]
    pub ids: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Scalar {
    Bool(bool),
    Number(f64),
    Text(String),
}

impl Scalar {
    fn label(&self) -> String {
        match self {
            Self::Bool(value) => value.to_string(),
            Self::Number(value) => value.to_string(),
            Self::Text(value) => serde_json::to_string(value).expect("string serialization"),
        }
    }
    fn finite(&self) -> bool {
        !matches!(self, Self::Number(value) if !value.is_finite())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewState {
    Selected,
    ForegroundPinned,
    PositionPinned,
    LayoutUnlocked,
    Inspected,
    Overview,
    Retained,
    Suggested,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Lt,
    Lte,
    Eq,
    Gte,
    Gt,
}

impl Comparison {
    fn compare(self, left: f64, right: f64) -> bool {
        match self {
            Self::Lt => left < right,
            Self::Lte => left <= right,
            Self::Eq => left == right,
            Self::Gte => left >= right,
            Self::Gt => left > right,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Lt => "lt",
            Self::Lte => "lte",
            Self::Eq => "eq",
            Self::Gte => "gte",
            Self::Gt => "gt",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Condition {
    Always,
    State {
        state: ViewState,
    },
    HasFact {
        fact: String,
    },
    Equals {
        fact: String,
        value: Scalar,
    },
    Number {
        fact: String,
        op: Comparison,
        value: f64,
    },
    ScreenSize {
        enter_below: f64,
        exit_above: f64,
    },
    All {
        conditions: Vec<Condition>,
    },
    Any {
        conditions: Vec<Condition>,
    },
    Not {
        condition: Box<Condition>,
    },
    Script {
        source: String,
    },
}

pub use sceno::RelationForm;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Effect {
    Representation { value: Representation },
    NodeMark { value: NodeMark },
    FieldForm { value: crate::FieldForm },
    Contexts { value: Vec<crate::contexts::ContextScene> },
    Details { visible: bool },
    RelationForm { value: RelationForm },
    Provenance { visible: bool },
    RegionGuides { visible: bool },
    DropPreviews { visible: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Property {
    Representation,
    Details,
    RelationForm,
    FieldForm,
    Contexts,
    Provenance,
    RegionGuides,
    DropPreviews,
}

impl Effect {
    pub fn property(&self) -> Property {
        match self {
            Self::Representation { .. } | Self::NodeMark { .. } => Property::Representation,
            Self::FieldForm { .. } => Property::FieldForm,
            Self::Contexts { .. } => Property::Contexts,
            Self::Details { .. } => Property::Details,
            Self::RelationForm { .. } => Property::RelationForm,
            Self::Provenance { .. } => Property::Provenance,
            Self::RegionGuides { .. } => Property::RegionGuides,
            Self::DropPreviews { .. } => Property::DropPreviews,
        }
    }
    pub fn affects_measurement(&self) -> bool {
        matches!(
            self,
            Self::Representation { .. } | Self::NodeMark { .. } | Self::Details { .. }
        )
    }
    fn matches_target(&self, kind: PrimitiveKind) -> bool {
        match self {
            Self::Representation { .. } | Self::NodeMark { .. } | Self::Details { .. } => kind == PrimitiveKind::Node,
            Self::RelationForm { .. } | Self::Provenance { .. } => kind == PrimitiveKind::Relation,
            Self::FieldForm { .. } | Self::RegionGuides { .. } | Self::DropPreviews { .. } => kind == PrimitiveKind::Field,
            Self::Contexts { .. } => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub priority: i32,
    pub target: Target,
    pub condition: Condition,
    pub effects: Vec<Effect>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RuleSet {
    pub version: u16,
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Context {
    pub id: String,
    pub kind: PrimitiveKind,
    #[serde(default)]
    pub facts: BTreeMap<String, Scalar>,
    #[serde(default)]
    pub states: BTreeSet<ViewState>,
    pub screen_size: Option<f64>,
    #[serde(default)]
    pub previous_matches: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputAvailability {
    pub states: BTreeSet<ViewState>,
    pub screen_size: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub rule_id: String,
    pub priority: i32,
    pub effect: Effect,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trace {
    pub rule_id: String,
    pub matched: bool,
    pub reason: String,
    pub winning_properties: Vec<Property>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Resolution {
    pub winners: BTreeMap<Property, Decision>,
    pub traces: Vec<Trace>,
    pub matched_rules: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    pub field: String,
    pub message: String,
}

impl Default for RuleSet {
    fn default() -> Self {
        Self {
            version: PRESENTATION_RULE_VERSION,
            rules: Vec::new(),
        }
    }
}

impl RuleSet {
    pub fn validate(&self) -> Result<(), Vec<Issue>> {
        let mut issues = Vec::new();
        if self.version != PRESENTATION_RULE_VERSION {
            issue(
                &mut issues,
                "version",
                "unsupported presentation rule version",
            );
        }
        if self.rules.len() > MAX_RULES {
            issue(&mut issues, "rules", "at most 256 rules are supported");
            return Err(issues);
        }
        let mut ids = BTreeSet::new();
        for (index, rule) in self.rules.iter().enumerate() {
            let path = format!("rules[{index}]");
            if rule.id.trim().is_empty() || !ids.insert(&rule.id) {
                issue(
                    &mut issues,
                    &format!("{path}.id"),
                    "rule IDs must be nonempty and unique",
                );
            }
            if rule.target.ids.iter().any(|id| id.trim().is_empty()) {
                issue(
                    &mut issues,
                    &format!("{path}.target.ids"),
                    "occurrence IDs must be nonempty",
                );
            }
            validate_condition(
                &rule.condition,
                &format!("{path}.condition"),
                0,
                &mut 0,
                &mut issues,
            );
            let mut properties = BTreeSet::new();
            if rule.effects.is_empty() {
                issue(
                    &mut issues,
                    &format!("{path}.effects"),
                    "a rule must declare an effect",
                );
            }
            for (effect_index, effect) in rule.effects.iter().enumerate() {
                if let Effect::NodeMark { value } = effect
                    && let Err(message) = value.validate()
                {
                    issue(
                        &mut issues,
                        &format!("rules[{index}].effects[{effect_index}]"),
                        &message,
                    );
                }
                let effect_path = format!("{path}.effects[{effect_index}]");
                if let Effect::Contexts { value } = effect {
                    for problem in crate::contexts::context_issues(value) {
                        issue(&mut issues, &effect_path, &problem.message);
                    }
                }
                if !effect.matches_target(rule.target.kind) {
                    issue(
                        &mut issues,
                        &effect_path,
                        "effect is incompatible with target kind",
                    );
                }
                if !properties.insert(effect.property()) {
                    issue(
                        &mut issues,
                        &effect_path,
                        "a rule may set each property only once",
                    );
                }
                if matches!(effect, Effect::Representation { value: Representation::Open { kind } } if kind.trim().is_empty())
                {
                    issue(
                        &mut issues,
                        &effect_path,
                        "open representations need a host-recognized kind",
                    );
                }
            }
        }
        if issues.is_empty() {
            Ok(())
        } else {
            Err(issues)
        }
    }

    pub fn resolve(&self, context: &Context) -> Result<Resolution, Vec<Issue>> {
        self.resolve_inner(context, None, None)
    }

    pub fn resolve_with_availability(
        &self,
        context: &Context,
        availability: &InputAvailability,
    ) -> Result<Resolution, Vec<Issue>> {
        self.resolve_inner(context, None, Some(availability))
    }

    fn resolve_inner(
        &self,
        context: &Context,
        mut engine: scripts::Engine<'_>,
        availability: Option<&InputAvailability>,
    ) -> Result<Resolution, Vec<Issue>> {
        self.validate()?;
        let mut issues = Vec::new();
        if engine.is_none() {
            for (index, rule) in self.rules.iter().enumerate() {
                if contains_script(&rule.condition) {
                    issue(
                        &mut issues,
                        &format!("rules[{index}].condition"),
                        "a script condition needs a script engine",
                    );
                }
            }
        }
        if context.id.trim().is_empty() {
            issue(&mut issues, "context.id", "an occurrence ID is required");
        }
        if context
            .screen_size
            .is_some_and(|size| !size.is_finite() || size < 0.0)
        {
            issue(
                &mut issues,
                "context.screen_size",
                "screen size must be finite and nonnegative",
            );
        }
        for (fact, value) in &context.facts {
            if !value.finite() {
                issue(
                    &mut issues,
                    &format!("context.facts.{fact}"),
                    "numeric facts must be finite",
                );
            }
        }
        if !issues.is_empty() {
            return Err(issues);
        }
        let mut result = Resolution {
            winners: BTreeMap::new(),
            traces: Vec::new(),
            matched_rules: BTreeSet::new(),
        };
        for rule in &self.rules {
            let (matched, reason) = if !rule.enabled {
                (false, "disabled".into())
            } else if rule.target.kind != context.kind
                || (!rule.target.ids.is_empty() && !rule.target.ids.contains(&context.id))
            {
                (false, "target does not include this occurrence".into())
            } else if let Some(reason) = availability
                .and_then(|availability| availability.unavailable(&rule.condition, context))
            {
                (
                    false,
                    format!("Host input unavailable: {reason}; rule skipped"),
                )
            } else {
                let previously_matched = context.previous_matches.contains(&rule.id);
                let bound = if contains_script(&rule.condition) {
                    scripts::bind(&mut engine, context, previously_matched)
                } else {
                    Ok(())
                };
                match bound {
                    Ok(()) => evaluate(&rule.condition, context, previously_matched, &mut engine)
                        .unwrap_or_else(|reason| (false, reason)),
                    Err(error) => (
                        false,
                        format!("script: could not bind the occurrence: {error}"),
                    ),
                }
            };
            if matched {
                result.matched_rules.insert(rule.id.clone());
                for effect in &rule.effects {
                    let key = effect.property();
                    if result
                        .winners
                        .get(&key)
                        .is_none_or(|winner| rule.priority >= winner.priority)
                    {
                        result.winners.insert(
                            key,
                            Decision {
                                rule_id: rule.id.clone(),
                                priority: rule.priority,
                                effect: effect.clone(),
                            },
                        );
                    }
                }
            }
            result.traces.push(Trace {
                rule_id: rule.id.clone(),
                matched,
                reason,
                winning_properties: Vec::new(),
            });
        }
        for trace in &mut result.traces {
            trace.winning_properties = result
                .winners
                .iter()
                .filter_map(|(key, winner)| (winner.rule_id == trace.rule_id).then_some(*key))
                .collect();
        }
        Ok(result)
    }
}

fn issue(issues: &mut Vec<Issue>, field: &str, message: &str) {
    issues.push(Issue {
        field: field.into(),
        message: message.into(),
    });
}

#[path = "presentation/mark.rs"]
mod mark;
pub use mark::{Body, Extent, Material, NodeMark, Paint, ROW_KIND, Silhouette};
#[path = "presentation/ladder.rs"]
mod ladder;
pub use ladder::{
    ConditionOperation, RepresentationCondition, RepresentationLadder, RepresentationMeasure,
    RepresentationRung, RepresentationState, default_representation_ladder, non_document_ladder,
};
#[path = "presentation/registry.rs"]
mod registry;
pub use registry::{
    BehaviorBinding, GRAPH_REPRESENTATION_REGISTRY_SCHEMA, GraphRepresentationRegistry,
    HostBehavior, HostGesture, PrimitiveProfile, RepresentationProfile,
    default_graph_representation_registry,
};

#[cfg(test)]
#[path = "presentation/tests.rs"]
mod tests;

#[path = "presentation/conditions.rs"]
mod conditions;

use conditions::validate_condition;

use conditions::evaluate;

use conditions::contains_script;
