//! How a strip of tabs is built, and what keys do on it.
use std::rc::Rc;

use super::{TabBar, TabBarNames, TabItem};
use crate::optional_action::Maybe;
use crate::pod::GenetElement;
use crate::runner::ItemFocus;
use crate::{
    AnyView, AttrValue, El, FOCUS_FOR_ATTRIBUTE, GenetCtx, Key, KeyEvent, ListAxis, ListNavigation,
    NamedKey, OptionalAction, Orientation, PointerClick, TabActivation, View, el, on_click, on_key,
    part, with_ids,
};

/// The class of a name in shaped tabs.
pub(super) const SHAPED_LABEL: &str = "shaped-tab-label";
/// Marks a shaped tab whose name has so few letters that cutting it off saves next to nothing.
const SHORT_NAME_ATTRIBUTE: &str = "data-cambium-short-name";
const SHORT_NAME: usize = 10;

fn class_with(base: &str, extra: Option<&str>) -> String {
    match extra {
        Some(extra) => format!("{base} {extra}"),
        None => base.to_string(),
    }
}

/// What goes with a tab when the strip is built: which one it is, what keys do on it, and what it
/// and its close button have in common.
struct Tab<'a, A, C> {
    item: &'a TabItem,
    names: TabBarNames,
    selected: bool,
    /// Whether Tab stops here. It stops at one tab, and at the button that closes that one.
    stop: bool,
    keys: Keys<A, C>,
}

struct Keys<A, C> {
    at: usize,
    navigation: ListNavigation,
    /// Whether an arrow key selects the tab that it leads to.
    selects: bool,
    was_selected: bool,
    /// Which tabs can be selected.
    usable: Rc<[bool]>,
    activate: A,
    close: Option<C>,
}

impl<A: Clone, C: Clone> Clone for Keys<A, C> {
    fn clone(&self) -> Self {
        Self {
            activate: self.activate.clone(),
            close: self.close.clone(),
            usable: self.usable.clone(),
            ..*self
        }
    }
}

impl<A, C> Keys<A, C> {
    /// `closes` says that the key was pressed on the close button.
    fn answer<State, Out>(&self, state: &mut State, event: &KeyEvent, closes: bool) -> Maybe<Out>
    where
        A: Fn(&mut State, usize),
        C: Fn(&mut State, usize) -> Out,
    {
        let presses = event.presses();
        let deletes = matches!(event.key, Key::Named(NamedKey::Delete)) && !event.is_shortcut();
        if let Some(close) = &self.close
            && (deletes || presses && closes)
        {
            event.prevent_default();
            // The app selects another tab for the one that was open. Else the next one follows.
            event.prop.request_item_focus(match self.was_selected {
                true => ItemFocus::Stop,
                false => ItemFocus::At("tab", self.at),
            });
            return Maybe(Some(close(state, self.at)));
        }
        if presses {
            (self.activate)(state, self.at);
            event.prevent_default();
        } else if let Some(next) = self.navigation.go(event, Some(self.at), |at| self.usable[at]) {
            if self.selects {
                (self.activate)(state, next);
                event
                    .prop
                    .request_item_focus(ItemFocus::Selected("tab", next));
            } else {
                event.prop.request_item_focus(ItemFocus::At("tab", next));
            }
            event.prevent_default();
        }
        Maybe(None)
    }
}

impl<A, C> Tab<'_, A, C> {
    fn id(&self) -> AttrValue {
        match &self.item.id {
            Some(id) => id.as_str().into(),
            None => part(tab_part(self.keys.at)),
        }
    }

    /// The look and the key of the tab, on whichever element is around all of it.
    fn dress<Seq, State, Action>(&self, tab: El<Seq, State, Action>) -> El<Seq, State, Action> {
        let mut tab = tab.attr(
            "class",
            if self.selected {
                class_with(
                    &class_with("tab selected", self.names.tab),
                    self.names.selected,
                )
            } else {
                class_with("tab", self.names.tab)
            },
        );
        if let Some(key) = &self.item.key {
            tab = tab.attr("data-tabkey", key.clone());
            if let Some(alias) = self.names.key_alias {
                tab = tab.attr(alias, key.clone());
            }
        }
        if let Some(accent) = self.item.accent {
            tab = tab.attr("style", accent.style());
        }
        tab
    }

    /// What makes an element the tab itself.
    fn mark<Seq, State, Action>(&self, tab: El<Seq, State, Action>) -> El<Seq, State, Action> {
        let mut tab = tab
            .attr("role", "tab")
            .attr(
                "aria-selected",
                if self.selected { "true" } else { "false" },
            )
            .attr("tabindex", if self.stop { "0" } else { "-1" });
        if self.names.label.is_some() {
            tab = tab.attr("aria-label", self.item.label.clone());
        }
        if let Some(mark) = self.item.mark {
            tab = tab.attr("aria-description", mark.description());
        }
        if let Some(panel) = &self.item.panel_id {
            tab = tab.attr("aria-controls", panel.clone());
        }
        if self.item.disabled {
            tab = tab.attr("aria-disabled", "true");
        }
        tab
    }

    fn view<State, Action, Out>(self, owns_panel: bool) -> TabView<State, Action>
    where
        State: 'static,
        Action: 'static,
        Out: OptionalAction<Action> + 'static,
        A: Fn(&mut State, usize) + Clone + 'static,
        C: Fn(&mut State, usize) -> Out + Clone + 'static,
    {
        let (names, label) = (self.names, &self.item.label);
        let face = self.item.face.clone().map(crate::face::<State, Action>);
        let bare = names.label.is_none().then(|| label.clone());
        let wrapped = names
            .label
            .map(|class| el::<_, State, Action>("span", label.clone()).attr("class", class));
        let mark = self.item.mark.map(|mark| {
            el::<_, State, Action>("span", mark.glyph())
                .attr("class", "tab-mark")
                .attr("data-mark", mark.token())
                .attr("aria-hidden", "true")
        });
        let content = (face, bare, wrapped, mark);
        let (at, activate, keys) = (self.keys.at, self.keys.activate.clone(), self.keys.clone());
        let usable = !self.item.disabled;
        let activate = move |state: &mut State, _: PointerClick| {
            if usable {
                activate(state, at);
            }
        };
        let is_short = names.label == Some(SHAPED_LABEL) && label.chars().count() <= SHORT_NAME;
        let short = is_short.then_some("");
        let controls_panel = owns_panel && self.selected && self.item.panel_id.is_none();
        let Some(close) = self.keys.close.clone() else {
            let mut tab = self.dress(self.mark(el::<_, State, Action>("div", content)));
            if let Some(short) = short {
                tab = tab.attr(SHORT_NAME_ATTRIBUTE, short);
            }
            if let Some(id) = &self.item.id {
                tab = tab.attr("id", id.clone());
            } else if owns_panel {
                tab = tab.attr("id", self.id());
            }
            if controls_panel {
                tab = tab.attr("aria-controls", part(TAB_PANEL_PART));
            }
            return Box::new(on_key(
                on_click(tab, activate),
                move |state: &mut State, event: KeyEvent| {
                    keys.answer::<State, Out>(state, &event, false)
                },
            ));
        };

        // What a tab holds is read as its name, so the button is beside it.
        let mut tab = self
            .mark(el::<_, State, Action>("span", content))
            .attr("class", "tab-main")
            .attr("id", self.id());
        if controls_panel {
            tab = tab.attr("aria-controls", part(TAB_PANEL_PART));
        }
        let button = el::<_, State, Action>("span", "\u{00d7}")
            .attr("class", class_with("tab-close", names.close))
            .attr("role", "button")
            .attr("aria-label", format!("Close {label}"))
            .attr("tabindex", if self.stop { "0" } else { "-1" })
            // Another tab has this button after the click.
            .attr(FOCUS_FOR_ATTRIBUTE, self.id());
        let button = on_click(button, move |state: &mut State, event: PointerClick| {
            event.stop_propagation();
            close(state, at)
        });
        let on_button = self.keys.clone();
        let children = (
            on_key(tab, move |state: &mut State, event: KeyEvent| {
                keys.answer::<State, Out>(state, &event, false)
            }),
            on_key(button, move |state: &mut State, event: KeyEvent| {
                on_button.answer::<State, Out>(state, &event, true)
            }),
        );
        let mut around = self
            .dress(el::<_, State, Action>("div", children))
            .attr(FOCUS_FOR_ATTRIBUTE, self.id());
        if let Some(short) = short {
            around = around.attr(SHORT_NAME_ATTRIBUTE, short);
        }
        Box::new(on_click(around, activate))
    }
}

type TabView<State, Action> = Box<dyn AnyView<State, Action, GenetCtx, GenetElement>>;

/// The part names of the n-th tab, and of the panel that a strip and it have around them.
pub(crate) fn tab_part(at: usize) -> String {
    format!("tab-{at}")
}
pub(crate) const TAB_PANEL_PART: &str = "tab-panel";

/// A strip of tabs. Tab stops at the selected one, and arrow keys go through them. With
/// `on_close` each has a button beside it that closes it, and Delete does the same.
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
    with_ids(tab_bar_with_panel(bar, false, on_activate, on_close))
}

/// The strip for a view that brings the panel too. Their parts are named in the `with_ids` around
/// both.
pub(crate) fn tab_bar_with_panel<State, Action, Out, A, C>(
    bar: TabBar<'_>,
    owns_panel: bool,
    on_activate: A,
    on_close: Option<C>,
) -> El<Vec<TabView<State, Action>>, State, Action>
where
    State: 'static,
    Action: 'static,
    Out: OptionalAction<Action> + 'static,
    A: Fn(&mut State, usize) + Clone + 'static,
    C: Fn(&mut State, usize) -> Out + Clone + 'static,
{
    let len = bar.items.len();
    let usable: Rc<[bool]> = bar.items.iter().map(|item| !item.disabled).collect();
    let first = usable.iter().position(|usable| *usable).unwrap_or(0);
    let stop = if usable.get(bar.selected) == Some(&true) {
        bar.selected
    } else {
        first
    };
    let vertical = bar.orientation == Orientation::Vertical;
    let navigation = ListNavigation::new(len)
        .wrapping()
        .with_axis(match vertical {
            true => ListAxis::Vertical,
            false => ListAxis::Horizontal,
        });
    let tabs = bar.items.iter().enumerate().map(|(at, item)| {
        let tab = Tab {
            item,
            names: bar.names,
            selected: at == bar.selected,
            stop: at == stop,
            keys: Keys {
                at,
                navigation,
                selects: bar.activation == TabActivation::Automatic,
                was_selected: at == bar.selected,
                usable: usable.clone(),
                activate: on_activate.clone(),
                close: on_close.clone(),
            },
        };
        tab.view::<State, Action, Out>(owns_panel)
    });
    let mut strip = el::<_, State, Action>("div", tabs.collect::<Vec<_>>())
        .attr("role", "tablist")
        .attr(
            "class",
            class_with(
                if bar.current {
                    "tablist current"
                } else {
                    "tablist"
                },
                bar.names.bar,
            ),
        );
    if !bar.label.is_empty() {
        strip = strip.attr("aria-label", bar.label.to_string());
    }
    if vertical {
        strip = strip.attr("aria-orientation", "vertical");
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
