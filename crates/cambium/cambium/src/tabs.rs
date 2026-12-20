use crate::pod::GenetElement;
use crate::{
    GenetCtx, Key, NamedKey, OptionalAction, PointerClick, View, clickable, el, focusable_if,
    on_click, on_key,
};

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
}

impl TabStrip {
    pub fn new(selected: usize) -> Self {
        Self {
            selected,
            label: "Tabs".into(),
            current: false,
        }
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
}

impl TabItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            key: None,
            accent: None,
            mark: None,
            face: None,
        }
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
        }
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

fn class_with(base: &str, extra: Option<&str>) -> String {
    match extra {
        Some(extra) => format!("{base} {extra}"),
        None => base.to_string(),
    }
}

pub fn tab_bar_view<State, Action, Out, A, C>(
    bar: TabBar<'_>,
    on_activate: A,
    on_close: Option<C>,
) -> impl View<State, Action, GenetCtx, Element = GenetElement> + use<State, Action, Out, A, C>
where
    State: 'static,
    Action: 'static,
    Out: OptionalAction<Action> + 'static,
    A: Fn(&mut State, usize) + Clone + 'static,
    C: Fn(&mut State, usize) -> Out + Clone + 'static,
{
    let len = bar.items.len();
    let names = bar.names;
    let tabs: Vec<_> = bar
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let selected = i == bar.selected;
            let close = on_close.clone().map(|close| {
                clickable(
                    el::<_, State, Action>("span", "\u{00d7}")
                        .attr("class", class_with("tab-close", names.close))
                        .attr("role", "button")
                        .attr("aria-label", format!("Close {}", item.label)),
                    move |state: &mut State, ev: PointerClick| {
                        ev.stop_propagation();
                        close(state, i)
                    },
                )
            });
            let bare = names.label.is_none().then(|| item.label.clone());
            let wrapped = names.label.map(|class| {
                el::<_, State, Action>("span", item.label.clone()).attr("class", class)
            });
            let mark = item.mark.map(|mark| {
                el::<_, State, Action>("span", mark.glyph())
                    .attr("class", "tab-mark")
                    .attr("data-mark", mark.token())
                    .attr("aria-hidden", "true")
            });
            let face = item.face.clone().map(crate::face::<State, Action>);
            let mut tab = el::<_, State, Action>("div", (face, bare, wrapped, mark, close))
                .attr("role", "tab")
                .attr("aria-selected", if selected { "true" } else { "false" })
                .attr("tabindex", if selected { "0" } else { "-1" })
                .attr(
                    "class",
                    if selected {
                        class_with(&class_with("tab selected", names.tab), names.selected)
                    } else {
                        class_with("tab", names.tab)
                    },
                );
            if names.label.is_some() {
                tab = tab.attr("aria-label", item.label.clone());
            }
            if let Some(mark) = item.mark {
                tab = tab.attr("aria-description", mark.description());
            }
            if let Some(key) = &item.key {
                tab = tab.attr("data-tabkey", key.clone());
                if let Some(alias) = names.key_alias {
                    tab = tab.attr(alias, key.clone());
                }
            }
            if let Some(accent) = item.accent {
                tab = tab.attr("style", accent.style());
            }
            let activate = on_activate.clone();
            let arrows = on_activate.clone();
            focusable_if(
                on_key(
                    on_click(tab, move |state: &mut State, _| activate(state, i)),
                    move |state: &mut State, event| {
                        let target = match event.key {
                            Key::Named(NamedKey::ArrowRight) => Some(step_index(i, 1, len)),
                            Key::Named(NamedKey::ArrowLeft) => Some(step_index(i, -1, len)),
                            Key::Named(NamedKey::Home) => Some(0),
                            Key::Named(NamedKey::End) if len > 0 => Some(len - 1),
                            _ => None,
                        };
                        if let Some(target) = target {
                            arrows(state, target);
                            event.prop.request_tab_focus(target);
                            event.prevent_default();
                        }
                    },
                ),
                selected,
            )
        })
        .collect();
    let mut strip = el::<_, State, Action>("div", tabs)
        .attr("role", "tablist")
        .attr(
            "class",
            class_with(
                if bar.current {
                    "tablist current"
                } else {
                    "tablist"
                },
                names.bar,
            ),
        );
    if !bar.label.is_empty() {
        strip = strip.attr("aria-label", bar.label.to_string());
    }
    for (name, value) in bar.attrs {
        strip = strip.attr(*name, value.clone());
    }
    if bar.current {
        strip.attr("aria-current", "true")
    } else {
        strip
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
        TabBar::new(items, state.selected)
            .with_label(&state.label)
            .with_current(state.current),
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
        TabBar::new(items, state.selected)
            .with_label(&state.label)
            .with_current(state.current),
        |s: &mut TabStrip, i| s.selected = i,
        Some(move |_: &mut TabStrip, i| on_close(i)),
    )
}

#[cfg(test)]
#[path = "tabs/tests.rs"]
mod tests;
