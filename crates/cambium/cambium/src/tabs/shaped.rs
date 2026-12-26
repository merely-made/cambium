//! Tabs on a panel with a drawn edge, which climbs around the selected tab as one line. The strip
//! is the same as any other. The host paints the edge behind it and the panel from the `--tabs-*`
//! properties of `shaped_tabs.css`, and slides it along when another tab is selected.
use super::view::{TAB_PANEL_PART, tab_bar_with_panel, tab_part};
use super::{TabBar, TabItem};
use crate::ids::leaf_key;
use crate::pod::GenetElement;
use crate::{GenetCtx, OptionalAction, Orientation, View, el, part, with_ids};
use meristem::ViewSequence;

pub const SHAPED_TABS_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/shaped_tabs.css"));

/// Marks the leaf that is the edge of a panel with tabs. The host looks after these leaves.
pub const TABS_SHAPE_ATTRIBUTE: &str = "data-cambium-tabs-shape";

/// Tabs with the panel that shows what the selected one stands for.
///
/// A theme sets the contour. Where the tabs don't fit they get narrower, down to a least width,
/// and then the strip scrolls. The accent colours of a tab aren't used, since a tab has the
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
    names.label = names.label.or(Some("shaped-tab-label"));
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
    let shape = drawn.then(|| {
        el::<_, State, Action>("custom-leaf", ())
            .attr("key", leaf_key("tabs-shape"))
            .attr("class", "shaped-tabs-shape")
            .attr(TABS_SHAPE_ATTRIBUTE, "")
            .attr("aria-hidden", "true")
    });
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
        el::<_, State, Action>("div", (shape, strip, content)).attr(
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
