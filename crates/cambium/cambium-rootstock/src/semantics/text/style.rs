use crate::{NodeId, OwnedLayout};
use accesskit::{Color, Node, TextAlign, TextDecoration, TextDecorationStyle};

/// How a stretch of text looks, as far as a screen reader can say it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TextStyle {
    family: Option<String>,
    size: Option<f32>,
    pub(super) weight: Option<f32>,
    italic: bool,
    underline: bool,
    struck: bool,
    color: Option<Color>,
    background: Option<Color>,
}

impl TextStyle {
    pub fn of(layout: &OwnedLayout, node: NodeId) -> Self {
        let value = |property| layout.computed_value(node, property);
        let is = |property, wanted: &str| {
            value(property).is_some_and(|value| value.split_whitespace().any(|word| word == wanted))
        };
        Self {
            family: value("font-family").and_then(|families| {
                let first = families.split(',').next()?.trim().trim_matches(['"', '\'']);
                (!first.is_empty() && first != "depends-on-user-agent").then(|| first.to_owned())
            }),
            size: value("font-size").and_then(|size| size.strip_suffix("px")?.trim().parse().ok()),
            weight: value("font-weight").and_then(|weight| match weight.as_str() {
                "normal" => Some(400.0),
                "bold" => Some(700.0),
                weight => weight.parse().ok(),
            }),
            italic: is("font-style", "italic") || is("font-style", "oblique"),
            underline: is("text-decoration-line", "underline"),
            struck: is("text-decoration-line", "line-through"),
            color: value("color").as_deref().and_then(color),
            background: value("background-color").as_deref().and_then(color),
        }
    }

    /// Shows through what is under it and keeps the lines drawn along it.
    pub fn lie_on(&mut self, under: &Self) {
        self.background = self.background.or(under.background);
        self.underline |= under.underline;
        self.struck |= under.struck;
    }

    pub fn clear(node: &mut Node) {
        node.clear_font_family();
        node.clear_font_size();
        node.clear_font_weight();
        node.clear_italic();
        node.clear_foreground_color();
        node.clear_background_color();
        node.clear_underline();
        node.clear_strikethrough();
    }

    /// Writes what differs from `base`, which the node inherits.
    pub fn write(&self, base: &Self, node: &mut Node) {
        if self.family != base.family
            && let Some(family) = &self.family
        {
            node.set_font_family(family.as_str());
        }
        if self.size != base.size
            && let Some(size) = self.size
        {
            node.set_font_size(size);
        }
        if self.weight != base.weight
            && let Some(weight) = self.weight
        {
            node.set_font_weight(weight);
        }
        if self.italic && !base.italic {
            node.set_italic();
        }
        if self.color != base.color
            && let Some(color) = self.color
        {
            node.set_foreground_color(color);
        }
        if self.background != base.background
            && let Some(color) = self.background
        {
            node.set_background_color(color);
        }
        let line = TextDecoration {
            style: TextDecorationStyle::Solid,
            color: self.color.unwrap_or(Color {
                red: 0,
                green: 0,
                blue: 0,
                alpha: 255,
            }),
        };
        if self.underline && !base.underline {
            node.set_underline(line);
        }
        if self.struck && !base.struck {
            node.set_strikethrough(line);
        }
    }
}

pub(super) fn alignment(layout: &OwnedLayout, node: NodeId) -> TextAlign {
    let is_rtl = layout.computed_value(node, "direction").as_deref() == Some("rtl");
    match (layout.computed_value(node, "text-align").as_deref(), is_rtl) {
        (Some("center"), _) => TextAlign::Center,
        (Some("justify"), _) => TextAlign::Justify,
        (Some("right"), _) | (Some("end"), false) | (None | Some("start"), true) => {
            TextAlign::Right
        },
        _ => TextAlign::Left,
    }
}

fn color(value: &str) -> Option<Color> {
    let channels = value.strip_prefix("rgb")?.trim_start_matches('a');
    let channels = channels.strip_prefix('(')?.strip_suffix(')')?;
    let mut channels = channels
        .split([',', ' ', '/'])
        .filter(|channel| !channel.is_empty())
        .map(|channel| channel.parse::<f32>().ok());
    let mut next = || channels.next().flatten();
    let (red, green, blue) = (next()?, next()?, next()?);
    let alpha = (next().unwrap_or(1.0) * 255.0).round() as u8;
    (alpha > 0).then_some(Color {
        red: red as u8,
        green: green as u8,
        blue: blue as u8,
        alpha,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_reads_from_its_computed_form() {
        let read = |value: &str| color(value).map(|c| [c.red, c.green, c.blue, c.alpha]);
        assert_eq!(read("rgb(16, 32, 48)"), Some([16, 32, 48, 255]));
        assert_eq!(read("rgba(1, 2, 3, 0.5)"), Some([1, 2, 3, 128]));
        assert_eq!(read("rgba(0, 0, 0, 0)"), None, "nothing is painted");
        assert_eq!(read("currentcolor"), None);
    }

    #[test]
    fn only_what_differs_from_the_field_is_written() {
        let base = TextStyle {
            size: Some(16.0),
            weight: Some(400.0),
            ..TextStyle::default()
        };
        let bold = TextStyle {
            weight: Some(700.0),
            italic: true,
            ..base.clone()
        };
        let mut node = Node::new(accesskit::Role::TextRun);
        bold.write(&base, &mut node);
        assert_eq!(node.font_weight(), Some(700.0));
        assert!(node.is_italic());
        assert_eq!(node.font_size(), None);
        let mut same = Node::new(accesskit::Role::TextRun);
        base.write(&base, &mut same);
        assert_eq!(same, Node::new(accesskit::Role::TextRun));
    }
}
