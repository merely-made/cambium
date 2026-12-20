use std::collections::BTreeSet;

use sceno::Representation;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Extent {
    Measured,
    Assigned,
    Encoded,
}

impl Extent {
    pub fn id(self) -> &'static str {
        match self {
            Self::Measured => "measured",
            Self::Assigned => "assigned",
            Self::Encoded => "encoded",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paint {
    #[default]
    Favicon,
    Derived,
    Sprite,
    Bare,
    Open {
        kind: String,
    },
}

impl Paint {
    pub fn as_code(&self) -> &str {
        match self {
            Self::Favicon => "favicon",
            Self::Derived => "derived",
            Self::Sprite => "sprite",
            Self::Bare => "bare",
            Self::Open { kind } => kind,
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "" | "favicon" => Self::Favicon,
            "derived" => Self::Derived,
            "sprite" => Self::Sprite,
            "bare" => Self::Bare,
            kind => Self::Open { kind: kind.into() },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Silhouette {
    #[default]
    Square,
    RoundedSquare,
    Circle,
    Diamond,
    Hexagon,
}

impl Silhouette {
    pub fn outline(self) -> Option<&'static [(f32, f32)]> {
        match self {
            Self::Diamond => Some(&[(0.0, -0.5), (0.5, 0.0), (0.0, 0.5), (-0.5, 0.0)]),
            Self::Hexagon => Some(&[
                (0.0, -0.5),
                (0.5, -0.25),
                (0.5, 0.25),
                (0.0, 0.5),
                (-0.5, 0.25),
                (-0.5, -0.25),
            ]),
            Self::Square | Self::RoundedSquare | Self::Circle => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Body {
    #[default]
    None,
    Silhouette(Silhouette),
    Hull,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub restitution: f32,
    pub friction: f32,
    pub density: f32,
}

pub const ROW_KIND: &str = "row";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NodeMark {
    pub detail: Representation,
    #[serde(default)]
    pub paint: Paint,
    #[serde(default)]
    pub body: Body,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
    pub accepts: BTreeSet<Extent>,
}

impl NodeMark {
    pub fn new(detail: Representation, accepts: impl IntoIterator<Item = Extent>) -> Self {
        Self {
            detail,
            paint: Paint::default(),
            body: Body::default(),
            material: None,
            accepts: accepts.into_iter().collect(),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.accepts.is_empty() {
            return Err("a mark must accept at least one extent".into());
        }
        if matches!(&self.detail, Representation::Open { kind } if kind.trim().is_empty())
            || matches!(&self.paint, Paint::Open { kind } if kind.trim().is_empty())
        {
            return Err("an open detail or paint needs a kind".into());
        }
        if let Some(material) = self.material
            && (!material.restitution.is_finite()
                || material.restitution < 0.0
                || !material.friction.is_finite()
                || material.friction < 0.0
                || !material.density.is_finite()
                || material.density <= 0.0)
        {
            return Err(
                "material values must be finite and nonnegative with positive density".into(),
            );
        }
        Ok(())
    }

    pub fn card() -> Self {
        Self::new(Representation::Card, [Extent::Measured, Extent::Assigned])
    }

    pub fn row() -> Self {
        let mut mark = Self::new(
            Representation::Open {
                kind: ROW_KIND.into(),
            },
            [Extent::Assigned],
        );
        mark.paint = Paint::Bare;
        mark
    }

    pub fn accepts(&self, extent: Extent) -> bool {
        self.accepts.contains(&extent)
    }

    pub fn label(&self) -> String {
        match &self.detail {
            Representation::Open { kind } => kind.clone(),
            other => format!("{other:?}").to_lowercase(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_codes_are_the_sidecars_byte_for_byte() {
        for (paint, code) in [
            (Paint::Favicon, "favicon"),
            (Paint::Derived, "derived"),
            (Paint::Sprite, "sprite"),
            (Paint::Bare, "bare"),
        ] {
            assert_eq!(paint.as_code(), code);
            assert_eq!(Paint::from_code(code), paint);
        }
        let own = Paint::from_code("portrait");
        assert_eq!(
            own,
            Paint::Open {
                kind: "portrait".into()
            }
        );
        assert_eq!(own.as_code(), "portrait");
        assert_eq!(Paint::from_code(""), Paint::Favicon);
    }

    #[test]
    fn a_mark_without_paint_or_body_reads_with_defaults() {
        let mark: NodeMark =
            serde_json::from_str(r#"{"detail":"Glyph","accepts":["measured"]}"#).unwrap();
        assert_eq!(mark.paint, Paint::Favicon);
        assert_eq!(mark.body, Body::None);
        assert!(mark.accepts(Extent::Measured));
        assert!(!mark.accepts(Extent::Assigned));
    }

    #[test]
    fn a_mark_round_trips() {
        let mark = NodeMark {
            material: None,
            detail: Representation::Card,
            paint: Paint::Open {
                kind: "meter".into(),
            },
            body: Body::Silhouette(Silhouette::Hexagon),
            accepts: [Extent::Measured, Extent::Encoded].into(),
        };
        let json = serde_json::to_string(&mark).unwrap();
        assert_eq!(serde_json::from_str::<NodeMark>(&json).unwrap(), mark);
        assert_eq!(
            serde_json::to_value(Body::Silhouette(Silhouette::RoundedSquare)).unwrap(),
            serde_json::json!({ "silhouette": "rounded_square" })
        );
    }

    #[test]
    fn polygonal_silhouettes_fit_the_unit_box() {
        for shape in [Silhouette::Diamond, Silhouette::Hexagon] {
            let outline = shape.outline().unwrap();
            assert!(outline.len() >= 4);
            assert!(
                outline
                    .iter()
                    .all(|(x, y)| x.abs() <= 0.5 && y.abs() <= 0.5)
            );
        }
        assert!(Silhouette::Circle.outline().is_none());
    }

    #[test]
    fn a_card_accepts_a_measured_or_assigned_extent() {
        let card = NodeMark::card();
        assert!(card.accepts(Extent::Measured) && card.accepts(Extent::Assigned));
        assert!(!card.accepts(Extent::Encoded));
        assert_eq!(card.label(), "card");
    }

    #[test]
    fn a_row_fills_the_rectangle_it_is_given() {
        let row = NodeMark::row();
        assert!(row.accepts(Extent::Assigned) && !row.accepts(Extent::Measured));
        assert_eq!(row.label(), ROW_KIND);
        assert_eq!(row.paint, Paint::Bare);
        assert!(row.validate().is_ok());
    }
}
