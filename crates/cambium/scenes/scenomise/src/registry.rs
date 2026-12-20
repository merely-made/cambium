use std::collections::HashMap;
use std::sync::Arc;

use sceno::{ScoreItem, Vec2};
use scenograph::options::OptionSpec;
use serde::{Deserialize, Serialize};

pub type ArrangementId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Disclosure {
    Axis,
    Embedding,
    Weight,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolverCapability {
    pub id: ArrangementId,
    pub display_name: String,
    pub description: Option<String>,
    pub is_deterministic: bool,
    pub requires: Vec<Disclosure>,
    pub recommended_max_items: Option<usize>,
    pub tags: Vec<String>,
    #[serde(default)]
    pub options: Vec<OptionSpec>,
    #[serde(default)]
    pub placed_forms: Vec<sceno::RelationForm>,
    #[serde(default)]
    pub frames: Vec<sceno::FrameKind>,
}

impl SolverCapability {
    pub fn new(id: impl Into<ArrangementId>, display_name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            display_name: display_name.into(),
            description: None,
            is_deterministic: true,
            requires: Vec::new(),
            recommended_max_items: None,
            tags: Vec::new(),
            options: Vec::new(),
            placed_forms: Vec::new(),
            frames: Vec::new(),
        }
    }
}

pub trait Solver: Send + Sync {
    fn capability(&self) -> SolverCapability;

    fn place(
        &self,
        config: &serde_json::Value,
        items: &[&ScoreItem],
    ) -> Result<Vec<Vec2>, SolveError>;

    fn place_in_frame(
        &self,
        _config: &serde_json::Value,
        _items: &[&ScoreItem],
        _frame: &sceno::Frame,
    ) -> Result<Vec<Vec2>, SolveError> {
        Err(SolveError::Unplaceable {
            id: self.capability().id,
            reason: "frame: this solver does not implement an explicit frame reader".into(),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SolveError {
    Unregistered(ArrangementId),
    MissingDisclosure {
        id: ArrangementId,
        required: Disclosure,
    },
    Unplaceable { id: ArrangementId, reason: String },
    CountMismatch {
        id: ArrangementId,
        items: usize,
        positions: usize,
    },
}

impl std::fmt::Display for SolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unregistered(id) => write!(f, "no solver registered for arrangement {id:?}"),
            Self::MissingDisclosure { id, required } => write!(
                f,
                "solver {id:?} reads {required:?}, which no item in the score disclosed"
            ),
            Self::Unplaceable { id, reason } => write!(f, "solver {id:?} declined: {reason}"),
            Self::CountMismatch {
                id,
                items,
                positions,
            } => write!(
                f,
                "solver {id:?} returned {positions} positions for {items} items"
            ),
        }
    }
}

impl std::error::Error for SolveError {}

#[derive(Debug, Clone, PartialEq)]
pub enum RegisterError {
    InvalidId(ArrangementId),
    DuplicateId(ArrangementId),
}

impl std::fmt::Display for RegisterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidId(id) => write!(f, "invalid arrangement id: {id:?}"),
            Self::DuplicateId(id) => write!(f, "arrangement id already registered: {id:?}"),
        }
    }
}

impl std::error::Error for RegisterError {}

#[derive(Default, Clone)]
pub struct SolverRegistry {
    solvers: HashMap<ArrangementId, Arc<dyn Solver>>,
}

impl std::fmt::Debug for SolverRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SolverRegistry")
            .field("ids", &self.solvers.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl SolverRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, solver: Arc<dyn Solver>) -> Result<(), RegisterError> {
        let id = solver.capability().id;
        if id.trim().is_empty() {
            return Err(RegisterError::InvalidId(id));
        }
        if self.solvers.contains_key(&id) {
            return Err(RegisterError::DuplicateId(id));
        }
        self.solvers.insert(id, solver);
        Ok(())
    }

    pub fn unregister(&mut self, id: &str) -> bool {
        self.solvers.remove(id).is_some()
    }

    pub fn resolve(&self, id: &str) -> Option<Arc<dyn Solver>> {
        self.solvers.get(id).cloned()
    }

    pub fn capabilities(&self) -> Vec<SolverCapability> {
        self.solvers.values().map(|s| s.capability()).collect()
    }

    pub fn filter_by_tag(&self, tag: &str) -> Vec<SolverCapability> {
        self.solvers
            .values()
            .map(|s| s.capability())
            .filter(|cap| cap.tags.iter().any(|known| known == tag))
            .collect()
    }

    pub fn len(&self) -> usize {
        self.solvers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.solvers.is_empty()
    }
}

pub fn solve_via(
    score: &sceno::Score,
    registry: &SolverRegistry,
) -> Result<sceno::Scene, SolveError> {
    solve_via_with_focus(score, registry, None)
}

pub(crate) fn solve_via_with_focus(
    score: &sceno::Score,
    registry: &SolverRegistry,
    partition_focus: Option<&str>,
) -> Result<sceno::Scene, SolveError> {
    crate::frames::validate_score(score, registry)?;
    let prepared = crate::frames::prepare(score)?;
    let score = &*prepared;
    let sceno::Arrangement::Custom { id, config } = &score.arrangement else {
        return Ok(crate::solve::solve_configured(
            score,
            partition_focus,
            |_| None,
        ));
    };

    let solver = registry
        .resolve(id)
        .ok_or_else(|| SolveError::Unregistered(id.clone()))?;
    let capability = solver.capability();

    for required in &capability.requires {
        let disclosed = score.items.iter().any(|item| match required {
            Disclosure::Axis => item.axis.is_some(),
            Disclosure::Embedding => item.embedding.is_some(),
            Disclosure::Weight => item.weight.is_some(),
        });
        if !disclosed && !score.items.is_empty() {
            return Err(SolveError::MissingDisclosure {
                id: id.clone(),
                required: *required,
            });
        }
    }

    let mut failure = None;
    let scene = crate::solve::solve_configured(score, None, |items| {
        match match &score.frame {
            Some(frame) => solver.place_in_frame(config, items, frame),
            None => solver.place(config, items),
        } {
            Ok(positions) if positions.len() == items.len() => Some(positions),
            Ok(positions) => {
                failure = Some(SolveError::CountMismatch {
                    id: id.clone(),
                    items: items.len(),
                    positions: positions.len(),
                });
                None
            },
            Err(error) => {
                failure = Some(error);
                None
            },
        }
    });

    match failure {
        Some(error) => Err(error),
        None => Ok(scene),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sceno::{
        Arrangement, AxisValue, Footprint, Placement, Representation, Score, Size2, SourceRef,
    };

    struct Line {
        capability: SolverCapability,
    }

    impl Line {
        fn new(requires: Vec<Disclosure>) -> Arc<dyn Solver> {
            Arc::new(Self {
                capability: SolverCapability {
                    requires,
                    ..SolverCapability::new("mod:test:line", "Test line")
                },
            })
        }
    }

    impl Solver for Line {
        fn capability(&self) -> SolverCapability {
            self.capability.clone()
        }

        fn place(
            &self,
            config: &serde_json::Value,
            items: &[&ScoreItem],
        ) -> Result<Vec<Vec2>, SolveError> {
            let pitch = config.get("pitch").and_then(|v| v.as_f64()).unwrap_or(10.0) as f32;
            Ok((0..items.len())
                .map(|index| Vec2::new(index as f32 * pitch, 0.0))
                .collect())
        }
    }

    struct Miscounts;

    impl Solver for Miscounts {
        fn capability(&self) -> SolverCapability {
            SolverCapability::new("mod:test:miscounts", "Miscounting solver")
        }

        fn place(
            &self,
            _config: &serde_json::Value,
            items: &[&ScoreItem],
        ) -> Result<Vec<Vec2>, SolveError> {
            Ok(vec![Vec2::ZERO; items.len().saturating_sub(1)])
        }
    }

    fn card(id: u32) -> ScoreItem {
        ScoreItem {
            source: SourceRef::new("fixture", id.to_string()),
            ordinal: id,
            footprint: Footprint::Rect {
                size: Size2::new(10.0, 10.0),
            },
            representation: Representation::Card,
            placement: Placement::Ordinal,
            layer: 0,
            visible: true,
            axis: None,
            embedding: None,
            weight: None,
        }
    }

    fn custom_score(config: serde_json::Value) -> Score {
        let mut score = Score::new(Arrangement::Custom {
            id: "mod:test:line".to_string(),
            config,
        });
        for id in 0..3 {
            score.items.push(card(id));
        }
        score
    }

    #[test]
    fn a_registered_solver_places_the_score() {
        let mut registry = SolverRegistry::new();
        registry.register(Line::new(Vec::new())).unwrap();

        let scene = solve_via(
            &custom_score(serde_json::json!({ "pitch": 25.0 })),
            &registry,
        )
        .expect("registered solver resolves");
        assert_eq!(scene.items.len(), 3);
        assert_eq!(scene.items[2].transform.translate, Vec2::new(50.0, 0.0));
    }

    #[test]
    fn the_config_reaches_the_solver() {
        let mut registry = SolverRegistry::new();
        registry.register(Line::new(Vec::new())).unwrap();
        let scene = solve_via(
            &custom_score(serde_json::json!({ "pitch": 1.0 })),
            &registry,
        )
        .unwrap();
        assert_eq!(scene.items[2].transform.translate, Vec2::new(2.0, 0.0));
    }

    #[test]
    fn an_unregistered_id_is_an_error_not_an_empty_canvas() {
        let registry = SolverRegistry::new();
        assert_eq!(
            solve_via(&custom_score(serde_json::json!({})), &registry),
            Err(SolveError::Unregistered("mod:test:line".to_string()))
        );
    }

    #[test]
    fn a_score_disclosing_nothing_the_solver_reads_fails_by_name() {
        let mut registry = SolverRegistry::new();
        registry
            .register(Line::new(vec![Disclosure::Axis]))
            .unwrap();
        assert_eq!(
            solve_via(&custom_score(serde_json::json!({})), &registry),
            Err(SolveError::MissingDisclosure {
                id: "mod:test:line".to_string(),
                required: Disclosure::Axis,
            })
        );
    }

    #[test]
    fn a_disclosed_score_satisfies_the_requirement() {
        let mut registry = SolverRegistry::new();
        registry
            .register(Line::new(vec![Disclosure::Axis]))
            .unwrap();
        let mut score = custom_score(serde_json::json!({}));
        score.items[1].axis = Some(AxisValue::Numeric(1.0));
        assert!(solve_via(&score, &registry).is_ok());
    }

    #[test]
    fn a_miscounting_solver_is_refused_rather_than_indexed_into() {
        let mut registry = SolverRegistry::new();
        registry.register(Arc::new(Miscounts)).unwrap();
        let mut score = custom_score(serde_json::json!({}));
        score.arrangement = Arrangement::Custom {
            id: "mod:test:miscounts".to_string(),
            config: serde_json::json!({}),
        };
        assert_eq!(
            solve_via(&score, &registry),
            Err(SolveError::CountMismatch {
                id: "mod:test:miscounts".to_string(),
                items: 3,
                positions: 2,
            })
        );
    }

    #[test]
    fn a_named_family_never_consults_the_registry() {
        let mut score = Score::new(Arrangement::Grid(sceno::Grid::default()));
        score.items.push(card(0));
        let scene = solve_via(&score, &SolverRegistry::new()).expect("built-ins need no registry");
        assert_eq!(scene.items.len(), 1);
    }

    #[test]
    fn ids_are_unique_and_replacement_is_explicit() {
        let mut registry = SolverRegistry::new();
        registry.register(Line::new(Vec::new())).unwrap();
        assert_eq!(
            registry.register(Line::new(Vec::new())),
            Err(RegisterError::DuplicateId("mod:test:line".to_string()))
        );
        assert!(registry.unregister("mod:test:line"));
        assert!(registry.register(Line::new(Vec::new())).is_ok());
    }

    #[test]
    fn an_empty_id_is_rejected() {
        struct Nameless;
        impl Solver for Nameless {
            fn capability(&self) -> SolverCapability {
                SolverCapability::new("   ", "Nameless")
            }
            fn place(
                &self,
                _config: &serde_json::Value,
                items: &[&ScoreItem],
            ) -> Result<Vec<Vec2>, SolveError> {
                Ok(vec![Vec2::ZERO; items.len()])
            }
        }
        let mut registry = SolverRegistry::new();
        assert!(matches!(
            registry.register(Arc::new(Nameless)),
            Err(RegisterError::InvalidId(_))
        ));
    }

    #[test]
    fn capabilities_filter_by_tag() {
        struct Tagged;
        impl Solver for Tagged {
            fn capability(&self) -> SolverCapability {
                SolverCapability {
                    tags: vec!["time-axis".to_string()],
                    ..SolverCapability::new("mod:test:tagged", "Tagged")
                }
            }
            fn place(
                &self,
                _config: &serde_json::Value,
                items: &[&ScoreItem],
            ) -> Result<Vec<Vec2>, SolveError> {
                Ok(vec![Vec2::ZERO; items.len()])
            }
        }
        let mut registry = SolverRegistry::new();
        registry.register(Line::new(Vec::new())).unwrap();
        registry.register(Arc::new(Tagged)).unwrap();
        assert_eq!(registry.capabilities().len(), 2);
        assert_eq!(registry.filter_by_tag("time-axis").len(), 1);
    }
}
