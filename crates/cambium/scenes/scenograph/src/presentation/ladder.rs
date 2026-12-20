use sceno::Representation;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepresentationMeasure {
    ScreenWidth,
    ScreenHeight,
    ZoomLevel,
    Recency,
    Focused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionOperation {
    LessThan,
    LessThanOrEqual,
    GreaterThan,
    GreaterThanOrEqual,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RepresentationCondition {
    pub measure: RepresentationMeasure,
    pub operation: ConditionOperation,
    pub threshold: f32,
    pub hysteresis: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RepresentationState {
    pub screen_width: f32,
    pub screen_height: f32,
    pub zoom_level: f32,
    pub recency: f32,
    pub focused: bool,
}

impl RepresentationState {
    fn measure(self, measure: RepresentationMeasure) -> f32 {
        match measure {
            RepresentationMeasure::ScreenWidth => self.screen_width,
            RepresentationMeasure::ScreenHeight => self.screen_height,
            RepresentationMeasure::ZoomLevel => self.zoom_level,
            RepresentationMeasure::Recency => self.recency,
            RepresentationMeasure::Focused => {
                if self.focused {
                    1.0
                } else {
                    0.0
                }
            },
        }
    }
}

impl RepresentationCondition {
    pub fn matches(self, state: RepresentationState, retaining: bool) -> bool {
        let value = state.measure(self.measure);
        if !value.is_finite() || !self.threshold.is_finite() || !self.hysteresis.is_finite() {
            return false;
        }
        let padding = if retaining {
            self.hysteresis.max(0.0)
        } else {
            0.0
        };
        match self.operation {
            ConditionOperation::LessThan => value < self.threshold + padding,
            ConditionOperation::LessThanOrEqual => value <= self.threshold + padding,
            ConditionOperation::GreaterThan => value > self.threshold - padding,
            ConditionOperation::GreaterThanOrEqual => value >= self.threshold - padding,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RepresentationRung {
    pub representation: Representation,
    pub conditions: Vec<RepresentationCondition>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RepresentationLadder {
    pub rungs: Vec<RepresentationRung>,
    pub fallback: Representation,
}

impl RepresentationLadder {
    pub fn select(
        &self,
        state: RepresentationState,
        previous: Option<&Representation>,
    ) -> Representation {
        self.rungs
            .iter()
            .find(|rung| {
                let retaining = previous == Some(&rung.representation);
                !rung.conditions.is_empty()
                    && rung
                        .conditions
                        .iter()
                        .all(|condition| condition.matches(state, retaining))
            })
            .map(|rung| rung.representation.clone())
            .unwrap_or_else(|| self.fallback.clone())
    }
}

pub fn default_representation_ladder() -> RepresentationLadder {
    RepresentationLadder {
        rungs: vec![
            RepresentationRung {
                representation: Representation::LivePane,
                conditions: vec![RepresentationCondition {
                    measure: RepresentationMeasure::Focused,
                    operation: ConditionOperation::GreaterThanOrEqual,
                    threshold: 1.0,
                    hysteresis: 0.0,
                }],
            },
            RepresentationRung {
                representation: Representation::Card,
                conditions: vec![
                    RepresentationCondition {
                        measure: RepresentationMeasure::ScreenWidth,
                        operation: ConditionOperation::GreaterThan,
                        threshold: 0.0,
                        hysteresis: 0.0,
                    },
                    RepresentationCondition {
                        measure: RepresentationMeasure::Recency,
                        operation: ConditionOperation::GreaterThanOrEqual,
                        threshold: 0.5,
                        hysteresis: 0.0,
                    },
                    RepresentationCondition {
                        measure: RepresentationMeasure::ZoomLevel,
                        operation: ConditionOperation::GreaterThanOrEqual,
                        threshold: 1.0,
                        hysteresis: 0.1,
                    },
                ],
            },
        ],
        fallback: Representation::Glyph,
    }
}

pub fn non_document_ladder() -> RepresentationLadder {
    let mut ladder = default_representation_ladder();
    ladder
        .rungs
        .retain(|rung| rung.representation != Representation::Card);
    ladder
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_ladder_selects_from_data_and_retains_through_hysteresis() {
        let ladder = default_representation_ladder();
        let state = |zoom_level, focused| RepresentationState {
            screen_width: 64.0 * zoom_level,
            screen_height: 64.0 * zoom_level,
            zoom_level,
            recency: 1.0,
            focused,
        };

        assert_eq!(ladder.select(state(1.0, false), None), Representation::Card);
        assert_eq!(
            ladder.select(state(0.95, false), Some(&Representation::Card)),
            Representation::Card
        );
        assert_eq!(
            ladder.select(state(0.89, false), Some(&Representation::Card)),
            Representation::Glyph
        );
        assert_eq!(
            ladder.select(state(0.95, false), Some(&Representation::Glyph)),
            Representation::Glyph
        );
        assert_eq!(
            ladder.select(state(0.4, true), Some(&Representation::Glyph)),
            Representation::LivePane
        );
    }

    #[test]
    fn data_that_is_not_a_document_never_reaches_the_card_rung() {
        let ladder = non_document_ladder();
        let state = |zoom_level, focused| RepresentationState {
            screen_width: 64.0 * zoom_level,
            screen_height: 64.0 * zoom_level,
            zoom_level,
            recency: 1.0,
            focused,
        };
        assert_eq!(ladder.select(state(2.0, false), None), Representation::Glyph);
        assert_eq!(ladder.select(state(0.4, true), None), Representation::LivePane);
    }
}
