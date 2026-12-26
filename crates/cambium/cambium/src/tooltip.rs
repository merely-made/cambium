//! A few words about a control. They show while the pointer rests on it or a key has brought the
//! focus to it, and screen readers speak them at any time.
use layout_dom_api::{LayoutDom, LayoutDomMut};
use meristem::{MessageCtx, MessageResult, Mut, View, ViewMarker};

use crate::{ElementView, GenetCtx, GenetElement, PopoverPlacement, attr_qual, el, part, with_ids};

/// For an element that holds both a control and a tip about it, or for a control with a tip of its
/// own. The runner sets [`SHOWS_ATTRIBUTE`] on it while the tip is to show, and styles do the rest.
pub const TIP_ATTRIBUTE: &str = "data-cambium-tip";
pub const SHOWS_ATTRIBUTE: &str = "data-cambium-shows";

const TIP: &str = "tip";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tooltip {
    pub words: String,
    pub placement: PopoverPlacement,
    /// The words are what the control is called, as for one that shows nothing but an icon. Else
    /// they say more about it than its name does.
    pub names: bool,
}

impl Tooltip {
    pub fn new(words: impl Into<String>) -> Self {
        Self {
            words: words.into(),
            placement: PopoverPlacement::default(),
            names: false,
        }
    }

    #[must_use]
    pub fn with_placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Gives the control its name.
    #[must_use]
    pub fn naming(mut self) -> Self {
        self.names = true;
        self
    }
}

impl<T: Into<String>> From<T> for Tooltip {
    fn from(words: T) -> Self {
        Self::new(words)
    }
}

/// Puts a tip beside a control. There is none while it has no words.
pub fn tooltip<V, State, Action>(
    tip: impl Into<Tooltip>,
    control: V,
) -> impl ElementView<State, Action>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
{
    let tip = tip.into();
    let there = !tip.words.is_empty();
    let attribute = if tip.names {
        "aria-labelledby"
    } else {
        "aria-describedby"
    };
    let control = Referring {
        child: control,
        attribute: there.then_some(attribute),
    };
    let words = there.then(|| {
        el::<_, State, Action>("span", tip.words)
            .attr("class", "tooltip")
            .attr("role", "tooltip")
            .attr("id", part(TIP))
            .attr("data-placement", tip.placement.token())
    });
    with_ids(
        el::<_, State, Action>("span", (control, words))
            .attr("class", "tooltip-anchor")
            .attr(TIP_ATTRIBUTE, ""),
    )
}

/// Adds the tip to what an attribute of the control refers to.
struct Referring<V> {
    child: V,
    attribute: Option<&'static str>,
}

struct ReferringState<S> {
    child_state: S,
    id: String,
}

fn ids_without(ids: Option<&str>, id: &str) -> Vec<String> {
    let ids = ids.unwrap_or_default().split_ascii_whitespace();
    ids.filter(|there| *there != id)
        .map(str::to_owned)
        .collect()
}

fn refer(element: &Mut<'_, GenetElement>, attribute: &str, id: &str, refers: bool) {
    let node = *element.node;
    let name = attr_qual(attribute);
    let mut dom = element.dom.borrow_mut();
    let before = dom.attribute(node, &name.ns, &name.local);
    let mut ids = ids_without(before, id);
    if refers {
        ids.push(id.to_owned());
    }
    let ids = ids.join(" ");
    if before.unwrap_or_default() == ids {
        return;
    }
    if ids.is_empty() {
        dom.remove_attribute(node, name);
    } else {
        dom.set_attribute(node, name, &ids);
    }
}

impl<V> ViewMarker for Referring<V> {}

impl<V, State, Action> View<State, Action, GenetCtx> for Referring<V>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
{
    type ViewState = ReferringState<V::ViewState>;
    type Element = GenetElement;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let id = ctx.id_of(TIP);
        let (mut element, child_state) = ctx.with_outer_ids(|ctx| self.child.build(ctx, app_state));
        if let Some(attribute) = self.attribute {
            refer(&element.as_mut(), attribute, &id, true);
        }
        (element, ReferringState { child_state, id })
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let id = ctx.id_of(TIP);
        ctx.with_outer_ids(|ctx| {
            self.child.rebuild(
                &prev.child,
                &mut state.child_state,
                ctx,
                element.reborrow_mut(),
                app_state,
            );
        });
        if let Some(attribute) = prev.attribute
            && (self.attribute != prev.attribute || state.id != id)
        {
            refer(&element, attribute, &state.id, false);
        }
        if let Some(attribute) = self.attribute {
            refer(&element, attribute, &id, true);
        }
        state.id = id;
    }

    fn teardown(
        &self,
        state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
    ) {
        self.child.teardown(&mut state.child_state, ctx, element);
    }

    fn message(
        &self,
        state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        self.child
            .message(&mut state.child_state, message, element, app_state)
    }
}

impl<V, State, Action> ElementView<State, Action> for Referring<V>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
{
}

#[cfg(test)]
#[path = "tooltip_tests.rs"]
mod tests;
