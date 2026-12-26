//! The line that a panel's edge follows around its selected tab.
use serde::{Deserialize, Serialize};

use super::Strength;

steps! {
    /// It climbs at the start of the tab and comes down at its end. From right to left it is
    /// mirrored.
    TabContour {
        Uneven "uneven" "Uneven facets",
        Facets "facets" "Facets",
        Rounded "rounded" "Rounded",
        Flare "flare" "Flared ends",
        Arch "arch" "Arch",
        Leaf "leaf" "Leaf",
        Ticket "ticket" "Ticket",
        Ribbon "ribbon" "Ribbon",
        Brace "brace" "Braces",
    }
}

/// How far the slopes come, as parts of the height of a tab.
struct Slopes {
    /// Beside a label, on the tab's own side of its edge or the neighbour's, at the start and
    /// at the end.
    beside: [f32; 2],
    /// Out along the panel, before the start and after the end.
    foot: [f32; 2],
}

impl TabContour {
    fn slopes(self, strength: Strength) -> Slopes {
        let a = 0.35 + 0.65 * strength.part();
        let of = |beside: [f32; 2], foot: [f32; 2]| Slopes {
            beside: beside.map(|part| part * a),
            foot: foot.map(|part| part * a),
        };
        match self {
            Self::Uneven => of([0.42, 0.27], [0.55, 0.25]),
            Self::Facets => of([0.24, 0.24], [0.4, 0.4]),
            Self::Rounded => of([0.05, 0.05], [0.32, 0.32]),
            Self::Flare => Slopes {
                foot: [0.1, 0.1],
                ..of([0.21, 0.21], [0.0, 0.0])
            },
            Self::Arch => of([0.27, 0.27], [0.7, 0.7]),
            Self::Leaf => of([0.3, 0.19], [0.75, 0.5]),
            Self::Ticket => of([0.21, 0.21], [0.0, 0.0]),
            Self::Ribbon => of([0.0, 0.3], [0.0, 0.0]),
            Self::Brace => of([0.25, 0.25], [0.45, 0.45]),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TabLook {
    pub contour: TabContour,
    pub strength: Strength,
}

/// What a look saved before there were tabs in it has.
impl Default for TabLook {
    fn default() -> Self {
        super::NamedLook::Facets.look().tabs
    }
}

impl TabLook {
    pub fn properties(&self) -> Vec<(String, String)> {
        let Slopes { beside, foot } = self.contour.slopes(self.strength);
        let part = |part: f32| format!("{part:.3}");
        [
            ("contour", self.contour.key().to_owned()),
            ("strength", format!("{:.2}", self.strength.part())),
            ("room-start", part(beside[0])),
            ("room-end", part(beside[1])),
            ("foot-start", part(foot[0])),
            ("foot-end", part(foot[1])),
        ]
        .map(|(name, value)| (format!("--tabard-tab-{name}"), value))
        .into()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TabLookChoice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contour: Option<TabContour>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength: Option<Strength>,
}

impl TabLookChoice {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn over(&self, below: TabLook) -> TabLook {
        TabLook {
            contour: self.contour.unwrap_or(below.contour),
            strength: self.strength.unwrap_or(below.strength),
        }
    }
}
