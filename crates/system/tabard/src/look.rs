//! How buttons and tabs look: a contour, an edge, a fill and a press for each kind of button, a
//! contour for the tabs, and how pronounced the contours are. A theme proposes a look, and a person's choice goes over it field by field.
use serde::{Deserialize, Serialize};

macro_rules! steps {
    ($(#[$note:meta])* $name:ident { $($(#[$mark:meta])* $step:ident $key:literal $label:literal,)* }) => {
        $(#[$note])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$mark])* $step,)* }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$step,)*];

            pub const fn key(self) -> &'static str {
                match self { $(Self::$step => $key,)* }
            }

            pub const fn label(self) -> &'static str {
                match self { $(Self::$step => $label,)* }
            }
        }
    };
}

mod tabs;
pub use tabs::{TabContour, TabLook, TabLookChoice};

steps! {
    /// The line a button's shape follows.
    Contour {
        Rounded "rounded" "Rounded",
        Facets "facets" "Facets",
        Flare "flare" "Flared ends",
        Arch "arch" "Arch",
        Leaf "leaf" "Leaf",
        Rhombus "rhombus" "Rhombus",
        Ticket "ticket" "Ticket",
        Ribbon "ribbon" "Ribbon",
        Brace "brace" "Braces",
    }
}

steps! {
    /// What is drawn along the contour.
    Edge {
        None "none" "None",
        Outline "outline" "Outline",
        Inner "inner" "Inner line",
        Ends "ends" "Ends only",
        #[serde(alias = "stroke")]
        Underline "underline" "Underline",
        Double "double" "Double underline",
        TopAndBottom "top_and_bottom" "Top and bottom",
    }
}

steps! {
    Fill {
        None "none" "None",
        Tint "tint" "Tint",
        Solid "solid" "Solid",
    }
}

steps! {
    /// What a button does while it is held.
    Press {
        None "none" "None",
        Contract "contract" "Contract",
        Sink "sink" "Sink",
        Flood "flood" "Flood",
    }
}

steps! {
    ButtonKind {
        Ordinary "ordinary" "Ordinary",
        Primary "primary" "Primary",
        Toolbar "toolbar" "Toolbar",
    }
}

steps! {
    NamedLook {
        Facets "facets" "Facets",
        Braces "braces" "Braces",
        // A working name: markik is to choose the real one.
        Mixed "mixed" "Mixed",
    }
}

impl Contour {
    /// The least strength at which this contour still reads as a shape in a 24 px button.
    pub const fn least_strength(self) -> Strength {
        Strength(match self {
            Self::Rounded => 0,
            Self::Leaf => 20,
            Self::Facets | Self::Arch | Self::Brace => 25,
            Self::Flare | Self::Ribbon => 30,
            Self::Rhombus => 35,
            Self::Ticket => 65,
        })
    }

    /// The room the contour takes at each end, as a part of the button's height.
    pub fn room(self, strength: Strength) -> f32 {
        let share = match self {
            Self::Rounded => 0.18,
            Self::Ticket => 0.22,
            Self::Flare => 0.24,
            Self::Ribbon => 0.3,
            Self::Facets | Self::Brace => 0.36,
            Self::Rhombus => 0.45,
            Self::Leaf => 0.62,
            Self::Arch => 0.75,
        };
        share * strength.part() + if self == Self::Brace { 0.1 } else { 0.0 }
    }
}

impl Edge {
    /// How much room lines beneath the label need below it, in px.
    pub const fn lift(self) -> u8 {
        match self {
            Self::Underline => 3,
            Self::Double => 8,
            _ => 0,
        }
    }
}

/// How pronounced the contours are, in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Strength(u8);

impl Strength {
    /// `None` above 100.
    pub const fn new(percent: u8) -> Option<Self> {
        if percent <= 100 {
            Some(Self(percent))
        } else {
            None
        }
    }

    pub const fn percent(self) -> u8 {
        self.0
    }

    /// From 0 to 1.
    pub fn part(self) -> f32 {
        f32::from(self.0) / 100.0
    }
}

impl TryFrom<u8> for Strength {
    type Error = String;

    fn try_from(percent: u8) -> Result<Self, Self::Error> {
        Self::new(percent).ok_or_else(|| format!("a strength is from 0 to 100, not {percent}"))
    }
}

impl From<Strength> for u8 {
    fn from(strength: Strength) -> Self {
        strength.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonShape {
    pub contour: Contour,
    pub edge: Edge,
    pub fill: Fill,
    pub press: Press,
}

impl ButtonShape {
    /// The room at each end, as a part of the height. A line inside the contour takes some too.
    pub fn room(&self, strength: Strength) -> f32 {
        let line = if self.edge == Edge::Inner { 0.16 } else { 0.0 };
        self.contour.room(strength) + line
    }
}

const fn shape(contour: Contour, edge: Edge, fill: Fill, press: Press) -> ButtonShape {
    ButtonShape {
        contour,
        edge,
        fill,
        press,
    }
}

const fn yes() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonLook {
    pub ordinary: ButtonShape,
    pub primary: ButtonShape,
    pub toolbar: ButtonShape,
    pub strength: Strength,
    /// In a group, the button that has the focus looks like the primary one.
    #[serde(default = "yes")]
    pub follow_focus: bool,
    #[serde(default)]
    pub tabs: TabLook,
}

impl Default for ButtonLook {
    fn default() -> Self {
        NamedLook::Facets.look()
    }
}

impl NamedLook {
    pub const fn look(self) -> ButtonLook {
        match self {
            Self::Facets => ButtonLook {
                ordinary: shape(Contour::Facets, Edge::Ends, Fill::None, Press::Contract),
                primary: shape(Contour::Facets, Edge::Inner, Fill::Solid, Press::Sink),
                toolbar: shape(Contour::Facets, Edge::None, Fill::None, Press::Flood),
                strength: Strength(55),
                follow_focus: true,
                tabs: TabLook {
                    contour: TabContour::Uneven,
                    strength: Strength(55),
                },
            },
            Self::Braces => ButtonLook {
                ordinary: shape(Contour::Brace, Edge::Ends, Fill::None, Press::Contract),
                primary: shape(Contour::Rhombus, Edge::Inner, Fill::Solid, Press::Contract),
                toolbar: shape(Contour::Rhombus, Edge::None, Fill::None, Press::Flood),
                strength: Strength(55),
                follow_focus: true,
                tabs: TabLook {
                    contour: TabContour::Arch,
                    strength: Strength(55),
                },
            },
            Self::Mixed => ButtonLook {
                ordinary: shape(Contour::Rounded, Edge::Ends, Fill::Tint, Press::Contract),
                primary: shape(Contour::Ticket, Edge::Outline, Fill::Solid, Press::Sink),
                toolbar: shape(Contour::Facets, Edge::None, Fill::Tint, Press::Flood),
                strength: Strength(35),
                follow_focus: true,
                tabs: TabLook {
                    contour: TabContour::Leaf,
                    strength: Strength(35),
                },
            },
        }
    }
}

impl ButtonLook {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub const fn shape(&self, kind: ButtonKind) -> ButtonShape {
        match kind {
            ButtonKind::Ordinary => self.ordinary,
            ButtonKind::Primary => self.primary,
            ButtonKind::Toolbar => self.toolbar,
        }
    }

    /// The look's strength, or the contour's own least one where that is more.
    pub fn strength_of(&self, kind: ButtonKind) -> Strength {
        self.strength.max(self.shape(kind).contour.least_strength())
    }

    pub fn properties(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for &kind in ButtonKind::ALL {
            let shape = self.shape(kind);
            let strength = self.strength_of(kind);
            let text = match shape.fill {
                Fill::Solid => "var(--tabard-color-on-primary)",
                Fill::None | Fill::Tint => "var(--tabard-color-accent)",
            };
            for (name, value) in [
                ("contour", shape.contour.key().to_owned()),
                ("edge", shape.edge.key().to_owned()),
                ("fill", shape.fill.key().to_owned()),
                ("press", shape.press.key().to_owned()),
                ("strength", format!("{:.2}", strength.part())),
                ("room", format!("{:.3}", shape.room(strength))),
                ("lift", format!("{}px", shape.edge.lift())),
                ("text", text.to_owned()),
            ] {
                out.push((format!("--tabard-button-{}-{name}", kind.key()), value));
            }
        }
        let follows = if self.follow_focus { "1" } else { "0" };
        out.push(("--tabard-button-follow-focus".into(), follows.into()));
        out.extend(self.tabs.properties());
        out
    }

    pub fn css_custom_properties(&self) -> String {
        let mut css = String::from(":root {\n");
        for (name, value) in self.properties() {
            css.push_str(&format!("  {name}: {value};\n"));
        }
        css.push_str("}\n");
        css
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonShapeChoice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contour: Option<Contour>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge: Option<Edge>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Fill>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub press: Option<Press>,
}

impl ButtonShapeChoice {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn over(&self, below: ButtonShape) -> ButtonShape {
        ButtonShape {
            contour: self.contour.unwrap_or(below.contour),
            edge: self.edge.unwrap_or(below.edge),
            fill: self.fill.unwrap_or(below.fill),
            press: self.press.unwrap_or(below.press),
        }
    }
}

/// What a person sets. A named look takes the place of the theme's, and the other fields go over
/// whichever of the two is there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonLookChoice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<NamedLook>,
    #[serde(default, skip_serializing_if = "ButtonShapeChoice::is_empty")]
    pub ordinary: ButtonShapeChoice,
    #[serde(default, skip_serializing_if = "ButtonShapeChoice::is_empty")]
    pub primary: ButtonShapeChoice,
    #[serde(default, skip_serializing_if = "ButtonShapeChoice::is_empty")]
    pub toolbar: ButtonShapeChoice,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength: Option<Strength>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_focus: Option<bool>,
    #[serde(default, skip_serializing_if = "TabLookChoice::is_empty")]
    pub tabs: TabLookChoice,
}

impl ButtonLookChoice {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn over(&self, theme: ButtonLook) -> ButtonLook {
        let below = self.look.map_or(theme, NamedLook::look);
        ButtonLook {
            ordinary: self.ordinary.over(below.ordinary),
            primary: self.primary.over(below.primary),
            toolbar: self.toolbar.over(below.toolbar),
            strength: self.strength.unwrap_or(below.strength),
            follow_focus: self.follow_focus.unwrap_or(below.follow_focus),
            tabs: self.tabs.over(below.tabs),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_written_as_its_key() {
        fn check<T: Copy + Serialize>(steps: &[T], key: fn(T) -> &'static str) {
            for step in steps {
                assert_eq!(serde_json::to_value(step).unwrap(), key(*step));
            }
        }
        check(Contour::ALL, Contour::key);
        check(Edge::ALL, Edge::key);
        check(Fill::ALL, Fill::key);
        check(Press::ALL, Press::key);
        check(ButtonKind::ALL, ButtonKind::key);
        check(NamedLook::ALL, NamedLook::key);
    }

    #[test]
    fn a_strength_ends_at_100() {
        assert_eq!(serde_json::from_str::<Strength>("100").unwrap().part(), 1.0);
        assert!(serde_json::from_str::<Strength>("101").is_err());
    }

    #[test]
    fn a_contour_keeps_its_least_strength_and_leaves_the_others_theirs() {
        let mixed = NamedLook::Mixed.look();
        assert_eq!(mixed.strength_of(ButtonKind::Ordinary).percent(), 35);
        assert_eq!(
            mixed.strength_of(ButtonKind::Primary),
            Contour::Ticket.least_strength()
        );
        assert!(mixed.strength_of(ButtonKind::Primary) > mixed.strength);
        let mut full = mixed;
        full.strength = Strength(100);
        assert_eq!(full.strength_of(ButtonKind::Primary).percent(), 100);
    }

    #[test]
    fn a_named_look_replaces_the_themes_and_a_field_goes_over_both() {
        let theme = ButtonLook {
            strength: Strength(80),
            ..ButtonLook::default()
        };
        let mut choice = ButtonLookChoice::default();
        assert_eq!(choice.over(theme), theme);

        choice.primary.press = Some(Press::Sink);
        let look = choice.over(theme);
        assert_eq!(
            look.primary,
            ButtonShape {
                press: Press::Sink,
                ..theme.primary
            }
        );
        assert_eq!(
            (look.ordinary, look.toolbar, look.strength),
            (theme.ordinary, theme.toolbar, theme.strength)
        );

        choice.look = Some(NamedLook::Mixed);
        choice.primary = ButtonShapeChoice {
            contour: Some(Contour::Arch),
            ..Default::default()
        };
        let mixed = NamedLook::Mixed.look();
        let look = choice.over(theme);
        assert_eq!(
            look.primary,
            ButtonShape {
                contour: Contour::Arch,
                ..mixed.primary
            }
        );
        assert_eq!(
            (look.ordinary, look.strength),
            (mixed.ordinary, mixed.strength)
        );
    }
}
