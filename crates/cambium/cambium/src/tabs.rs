use crate::pod::GenetElement;
use crate::{GenetCtx, OptionalAction, Orientation, TabActivation, View};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabStripPolicy {
    #[default]
    Always,
    Multiple,
}
impl TabStripPolicy {
    pub fn visible(self, members: usize) -> bool {
        match self {
            Self::Always => true,
            Self::Multiple => members > 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabStrip {
    pub selected: usize,
    pub label: String,
    pub current: bool,
    pub orientation: Orientation,
    pub activation: TabActivation,
}

impl TabStrip {
    pub fn new(selected: usize) -> Self {
        Self {
            selected,
            label: "Tabs".into(),
            current: false,
            orientation: Orientation::Horizontal,
            activation: TabActivation::Automatic,
        }
    }

    pub fn with_orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn with_activation(mut self, activation: TabActivation) -> Self {
        self.activation = activation;
        self
    }

    fn bar<'a>(&'a self, items: &'a [TabItem]) -> TabBar<'a> {
        TabBar::new(items, self.selected)
            .with_label(&self.label)
            .with_current(self.current)
            .with_orientation(self.orientation)
            .with_activation(self.activation)
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn with_current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    pub fn step(&mut self, delta: isize, len: usize) {
        self.selected = step_index(self.selected, delta, len);
    }
}

fn step_index(from: usize, delta: isize, len: usize) -> usize {
    if len == 0 {
        return from;
    }
    let cur = from.min(len - 1) as isize;
    (cur + delta).rem_euclid(len as isize) as usize
}

impl Default for TabStrip {
    fn default() -> Self {
        Self::new(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabAccentColors {
    pub background: [u8; 3],
    pub foreground: [u8; 3],
}

impl TabAccentColors {
    pub fn new(background: [u8; 3], foreground: [u8; 3]) -> Self {
        Self {
            background,
            foreground,
        }
    }

    fn style(self) -> String {
        format!(
            "background-color: rgb({}, {}, {}); color: rgb({}, {}, {});",
            self.background[0],
            self.background[1],
            self.background[2],
            self.foreground[0],
            self.foreground[1],
            self.foreground[2],
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabMark {
    Modified,
    Attention,
}

impl TabMark {
    pub fn token(self) -> &'static str {
        match self {
            Self::Modified => "modified",
            Self::Attention => "attention",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Modified => "Unsaved changes",
            Self::Attention => "Needs attention",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Self::Modified => "\u{25cf}",
            Self::Attention => "!",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabItem {
    pub label: String,
    pub key: Option<String>,
    pub accent: Option<TabAccentColors>,
    pub mark: Option<TabMark>,
    pub face: Option<String>,
    /// The tab's own id, for its panel to name it by.
    pub id: Option<String>,
    pub panel_id: Option<String>,
    /// It can't be selected, and the arrow keys pass over it.
    pub disabled: bool,
}

impl TabItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            key: None,
            accent: None,
            mark: None,
            face: None,
            id: None,
            panel_id: None,
            disabled: false,
        }
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn controls(mut self, panel_id: impl Into<String>) -> Self {
        self.panel_id = Some(panel_id.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn with_face(mut self, url: impl Into<String>) -> Self {
        self.face = Some(url.into());
        self
    }

    pub fn with_mark(mut self, mark: TabMark) -> Self {
        self.mark = Some(mark);
        self
    }

    pub fn with_key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn with_accent(mut self, accent: TabAccentColors) -> Self {
        self.accent = Some(accent);
        self
    }
}

impl From<&str> for TabItem {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

impl From<String> for TabItem {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TabBarNames {
    pub bar: Option<&'static str>,
    pub tab: Option<&'static str>,
    pub selected: Option<&'static str>,
    pub close: Option<&'static str>,
    pub label: Option<&'static str>,
    pub key_alias: Option<&'static str>,
}

pub struct TabBar<'a> {
    pub items: &'a [TabItem],
    pub selected: usize,
    pub label: &'a str,
    pub current: bool,
    pub names: TabBarNames,
    pub attrs: &'a [(&'a str, String)],
    pub orientation: Orientation,
    pub activation: TabActivation,
}

impl<'a> TabBar<'a> {
    pub fn new(items: &'a [TabItem], selected: usize) -> Self {
        Self {
            items,
            selected,
            label: "",
            current: false,
            names: TabBarNames::default(),
            attrs: &[],
            orientation: Orientation::Horizontal,
            activation: TabActivation::Automatic,
        }
    }

    pub fn with_orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn with_activation(mut self, activation: TabActivation) -> Self {
        self.activation = activation;
        self
    }

    pub fn with_label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }

    pub fn with_current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    pub fn with_names(mut self, names: TabBarNames) -> Self {
        self.names = names;
        self
    }

    pub fn with_attrs(mut self, attrs: &'a [(&'a str, String)]) -> Self {
        self.attrs = attrs;
        self
    }
}

pub fn tab_strip<Action>(
    state: &TabStrip,
    tabs: &[&str],
) -> impl View<TabStrip, Action, GenetCtx, Element = GenetElement> + use<Action>
where
    Action: 'static,
{
    let items: Vec<TabItem> = tabs.iter().map(|label| TabItem::from(*label)).collect();
    tab_strip_items(state, &items)
}

pub fn tab_strip_items<Action>(
    state: &TabStrip,
    items: &[TabItem],
) -> impl View<TabStrip, Action, GenetCtx, Element = GenetElement> + use<Action>
where
    Action: 'static,
{
    tab_bar_view::<TabStrip, Action, (), _, fn(&mut TabStrip, usize)>(
        state.bar(items),
        |s: &mut TabStrip, i| s.selected = i,
        None,
    )
}

pub fn tab_strip_closable<Action, Out, F>(
    state: &TabStrip,
    items: &[TabItem],
    on_close: F,
) -> impl View<TabStrip, Action, GenetCtx, Element = GenetElement> + use<Action, Out, F>
where
    Action: 'static,
    Out: OptionalAction<Action> + 'static,
    F: Fn(usize) -> Out + Clone + 'static,
{
    tab_bar_view(
        state.bar(items),
        |s: &mut TabStrip, i| s.selected = i,
        Some(move |_: &mut TabStrip, i| on_close(i)),
    )
}

#[path = "tabs/shaped.rs"]
mod shaped;
#[path = "tabs/view.rs"]
mod view;
pub use shaped::{
    SHAPED_TABS_CSS, TAB_WEARS_ATTRIBUTE, TABS_FADE_ATTRIBUTE, TABS_SHAPE_ATTRIBUTE, shaped_tabs,
};
pub use view::tab_bar_view;
pub(crate) use view::{TAB_PANEL_PART, tab_bar_with_panel, tab_part};

#[cfg(test)]
#[path = "tabs/tests.rs"]
mod tests;
