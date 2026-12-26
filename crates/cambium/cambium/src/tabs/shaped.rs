//! Tabs on a panel with a drawn edge, which climbs around the selected tab as one line. The strip
//! is the same as any other. The host paints the edge behind it and the panel from the `--tabs-*`
//! properties of `shaped_tabs.css`, and slides it along when another tab is selected.
use super::view::{SHAPED_LABEL, TAB_PANEL_PART, tab_bar_with_panel, tab_part};
use super::{TabBar, TabItem};
use crate::ids::leaf_key;
use crate::pod::GenetElement;
use crate::{GenetCtx, OptionalAction, Orientation, View, el, part, with_ids};
use meristem::ViewSequence;

pub const SHAPED_TABS_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/shaped_tabs.css"));

/// Marks the leaf that is the edge of a panel with tabs. The host looks after these leaves.
pub const TABS_SHAPE_ATTRIBUTE: &str = "data-cambium-tabs-shape";

/// Marks the leaf over the strip that fades the names at a side with more tabs.
pub const TABS_FADE_ATTRIBUTE: &str = "data-cambium-tabs-fade";

/// The host marks a tab `ordinary` or `selected` while its name has the colour of the other state,
/// since the raised part has yet to reach it or to leave it.
pub const TAB_WEARS_ATTRIBUTE: &str = "data-cambium-tab-wears";

/// Tabs with the panel that shows what the selected one stands for.
///
/// A theme sets the contour. Where the tabs don't fit they get narrower, down to a least width, and
/// then the strip scrolls. In a small window names of up to ten letters stay whole. The accent colours of a tab aren't used, since a tab has the
/// colour of its panel.
///
/// Vertical tabs have the ordinary look, beside the panel.
pub fn shaped_tabs<State, Action, Out, Seq, A, C>(
    bar: TabBar<'_>,
    panel: Seq,
    on_activate: A,
    on_close: Option<C>,
) -> impl View<State, Action, GenetCtx, Element = GenetElement> + use<State, Action, Out, Seq, A, C>
where
    State: 'static,
    Action: 'static,
    Out: OptionalAction<Action> + 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
    A: Fn(&mut State, usize) + Clone + 'static,
    C: Fn(&mut State, usize) -> Out + Clone + 'static,
{
    let drawn = bar.orientation == Orientation::Horizontal;
    let items: Vec<TabItem> = match drawn {
        true => bar.items.iter().cloned().map(without_accent).collect(),
        false => bar.items.to_vec(),
    };
    let mut names = bar.names;
    names.label = names.label.or(Some(SHAPED_LABEL));
    let selected = items.get(bar.selected).cloned();
    let at = bar.selected;
    let strip = tab_bar_with_panel(
        TabBar {
            items: &items,
            names,
            ..bar
        },
        true,
        on_activate,
        on_close,
    );
    let leaf = |key: &'static str, class: &'static str, mark: &'static str| {
        el::<_, State, Action>("custom-leaf", ())
            .attr("key", leaf_key(key))
            .attr("class", class)
            .attr(mark, "")
            .attr("aria-hidden", "true")
    };
    let shape = drawn.then(|| leaf("tabs-shape", "shaped-tabs-shape", TABS_SHAPE_ATTRIBUTE));
    let fade = drawn.then(|| leaf("tabs-fade", "shaped-tabs-fade", TABS_FADE_ATTRIBUTE));
    let mut content = el::<_, State, Action>("div", panel)
        .attr("class", "shaped-tabs-panel")
        .attr("role", "tabpanel");
    if let Some(item) = selected {
        content = match item.panel_id {
            Some(id) => content.attr("id", id),
            None => content.attr("id", part(TAB_PANEL_PART)),
        };
        content = match item.id {
            Some(id) => content.attr("aria-labelledby", id),
            None => content.attr("aria-labelledby", part(tab_part(at))),
        };
    }
    with_ids(
        el::<_, State, Action>("div", (shape, strip, fade, content)).attr(
            "class",
            match drawn {
                true => "shaped-tabs",
                false => "shaped-tabs-beside",
            },
        ),
    )
}

fn without_accent(item: TabItem) -> TabItem {
    TabItem {
        accent: None,
        ..item
    }
}
