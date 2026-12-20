use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptionSpec {
    pub key: String,
    pub label: String,
    pub kind: OptionKind,
    pub default: OptionDefault,
}

impl OptionSpec {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        kind: OptionKind,
        default: OptionDefault,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind,
            default,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum OptionKind {
    Finite,
    Positive,
    Count,
    Depth,
    Flag,
    Choice { names: Vec<String> },
    List,
}

impl OptionKind {
    pub fn refusal(&self, value: &str) -> Option<String> {
        let ok = match self {
            Self::Finite => value.parse::<f32>().is_ok_and(f32::is_finite),
            Self::Positive => value.parse::<f32>().is_ok_and(|v| v.is_finite() && v > 0.0),
            Self::Count => value.parse::<u32>().is_ok_and(|v| v > 0),
            Self::Depth => value.parse::<u8>().is_ok(),
            Self::Flag => matches!(value, "true" | "false"),
            Self::Choice { names } => names.iter().any(|name| name == value),
            Self::List => true,
        };
        (!ok).then(|| match self {
            Self::Finite => "needs a finite number".to_string(),
            Self::Positive => "needs a positive finite number".to_string(),
            Self::Count => "needs a positive whole number".to_string(),
            Self::Depth => "needs a whole number from 0 to 255".to_string(),
            Self::Flag => "needs true or false".to_string(),
            Self::Choice { names } => format!("needs one of {}", names.join(", ")),
            Self::List => unreachable!("a list accepts any text"),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "value")]
pub enum OptionDefault {
    Value(String),
    Measured(String),
    Auto,
    Empty,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn specs() -> Vec<OptionSpec> {
        vec![
            OptionSpec::new(
                "cell_width",
                "Cell width",
                OptionKind::Positive,
                OptionDefault::Measured("the largest item's width".into()),
            ),
            OptionSpec::new(
                "curve",
                "Curve",
                OptionKind::Choice {
                    names: vec!["square_root".into(), "linear".into()],
                },
                OptionDefault::Value("square_root".into()),
            ),
            OptionSpec::new("depth", "Depth", OptionKind::Depth, OptionDefault::Auto),
            OptionSpec::new(
                "column_order",
                "Column order",
                OptionKind::List,
                OptionDefault::Empty,
            ),
        ]
    }

    #[test]
    fn a_declaration_round_trips_and_serializes_the_same_way_twice() {
        let first = serde_json::to_string(&specs()).expect("serializes");
        let back: Vec<OptionSpec> = serde_json::from_str(&first).expect("deserializes");
        assert_eq!(back, specs());
        assert_eq!(serde_json::to_string(&back).unwrap(), first);
        assert!(first.contains(r#""kind":{"kind":"choice","names":["square_root","linear"]}"#));
        assert!(
            first.contains(r#""default":{"kind":"measured","value":"the largest item's width"}"#)
        );
        assert!(first.contains(r#""default":{"kind":"auto"}"#));
    }

    #[test]
    fn each_kind_refuses_in_the_readers_words() {
        assert_eq!(OptionKind::Finite.refusal("1.5"), None);
        assert_eq!(
            OptionKind::Finite.refusal("inf").as_deref(),
            Some("needs a finite number")
        );
        assert_eq!(
            OptionKind::Positive.refusal("0").as_deref(),
            Some("needs a positive finite number")
        );
        assert_eq!(
            OptionKind::Count.refusal("0").as_deref(),
            Some("needs a positive whole number")
        );
        assert_eq!(OptionKind::Depth.refusal("255"), None);
        assert_eq!(
            OptionKind::Depth.refusal("256").as_deref(),
            Some("needs a whole number from 0 to 255")
        );
        assert_eq!(
            OptionKind::Flag.refusal("yes").as_deref(),
            Some("needs true or false")
        );
        let choice = OptionKind::Choice {
            names: vec!["a".into(), "b".into()],
        };
        assert_eq!(choice.refusal("b"), None);
        assert_eq!(choice.refusal("c").as_deref(), Some("needs one of a, b"));
        assert_eq!(OptionKind::List.refusal("x, y"), None);
    }
}
