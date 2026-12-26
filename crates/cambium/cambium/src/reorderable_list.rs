use std::hash::Hash;

use meristem::ViewSequence;

use crate::carry::{Carry, CarryStep};
use crate::{
    Action, FocusEvent, FocusPhase, GenetCtx, GenetElement, HoverEvent, Key, KeyEvent, Keyed,
    ListNavigation, NamedKey, PointerEvent, View, el, on_focus, on_hover, on_key, on_pointer,
    request_focus,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReorderItem<Id> {
    pub id: Id,
    pub label: String,
    pub dom_id: String,
}

impl<Id> ReorderItem<Id> {
    pub fn new(id: Id, label: impl Into<String>) -> Self
    where
        Id: ToString,
    {
        let dom_id = id.to_string();
        Self {
            id,
            label: label.into(),
            dom_id,
        }
    }

    pub fn with_dom_id(mut self, dom_id: impl Into<String>) -> Self {
        self.dom_id = dom_id.into();
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReorderMove<Id> {
    pub id: Id,
    pub from: usize,
    pub to: usize,
}

impl<Id> Action for ReorderMove<Id> {}

#[derive(Clone, Debug, PartialEq)]
struct DragState<Id> {
    id: Id,
    label: String,
    origin: usize,
    destination: usize,
    original_order: Vec<Id>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReorderState<Id> {
    pub id: String,
    pub label: String,
    active: Option<Id>,
    drag: Option<DragState<Id>>,
    carry: Carry,
    /// How far down in its row the pointer took the item, from 0 to 1.
    grab: f32,
    focus_active: bool,
    announcement: String,
}

impl<Id> Default for ReorderState<Id> {
    fn default() -> Self {
        Self {
            id: "cambium-reorder".into(),
            label: "Reorderable list".into(),
            active: None,
            drag: None,
            carry: Carry::Free,
            grab: 0.5,
            focus_active: false,
            announcement: String::new(),
        }
    }
}

impl<Id> ReorderState<Id> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn with_active(mut self, active: Id) -> Self {
        self.active = Some(active);
        self
    }

    pub fn active(&self) -> Option<&Id> {
        self.active.as_ref()
    }

    pub fn dragged(&self) -> Option<&Id> {
        self.drag.as_ref().map(|drag| &drag.id)
    }

    pub fn destination(&self) -> Option<usize> {
        self.drag.as_ref().map(|drag| drag.destination)
    }

    pub fn announcement(&self) -> &str {
        &self.announcement
    }

    pub fn cancel(&mut self) {
        self.carry = Carry::Free;
        if let Some(drag) = self.drag.take() {
            self.active = Some(drag.id);
            self.focus_active = true;
            self.announcement = format!("Cancelled move for {}", drag.label);
        }
    }
}

impl<Id> ReorderState<Id>
where
    Id: Clone + Eq,
{
    fn reconcile(&mut self, items: &[ReorderItem<Id>]) {
        let order: Vec<_> = items.iter().map(|item| item.id.clone()).collect();
        if self
            .active
            .as_ref()
            .is_none_or(|active| !order.contains(active))
        {
            self.active = order.first().cloned();
            self.focus_active = false;
        }
        if self
            .drag
            .as_ref()
            .is_some_and(|drag| drag.original_order != order)
        {
            self.drag = None;
            self.carry = Carry::Free;
            self.announcement = "Move cancelled because the list changed".into();
        }
    }

    fn begin(&mut self, item: &ReorderItem<Id>, origin: usize, order: &[Id]) {
        self.active = Some(item.id.clone());
        self.focus_active = true;
        self.announcement = format!("Picked up {}, position {}", item.label, origin + 1);
        self.drag = Some(DragState {
            id: item.id.clone(),
            label: item.label.clone(),
            origin,
            destination: origin,
            original_order: order.to_vec(),
        });
    }

    fn set_destination(&mut self, destination: usize, len: usize) {
        if let Some(drag) = self.drag.as_mut() {
            drag.destination = destination.min(len.saturating_sub(1));
            self.announcement = format!(
                "Moving {}, position {} of {}",
                drag.label,
                drag.destination + 1,
                len
            );
        }
    }

    /// Moves the item to where the pointer is, seen from the item's own row.
    fn follow(&mut self, (_, y): (f32, f32), (_, height): (f32, f32), len: usize) {
        let origin = self.drag.as_ref().map(|drag| drag.origin);
        if let Some(origin) = origin.filter(|_| height > 0.0) {
            let rows = (y / height - self.grab).round() as isize;
            self.set_destination((origin as isize + rows).max(0) as usize, len);
        }
    }

    fn finish(&mut self) -> Option<ReorderMove<Id>> {
        self.carry = Carry::Free;
        let drag = self.drag.take()?;
        self.active = Some(drag.id.clone());
        self.focus_active = true;
        if drag.origin == drag.destination {
            self.announcement = format!("{} stayed in position {}", drag.label, drag.origin + 1);
            return None;
        }
        self.announcement = format!(
            "Moved {} from position {} to {}",
            drag.label,
            drag.origin + 1,
            drag.destination + 1
        );
        Some(ReorderMove {
            id: drag.id,
            from: drag.origin,
            to: drag.destination,
        })
    }
}

pub fn reorderable_list<Id>(
    state: &mut ReorderState<Id>,
    items: &[ReorderItem<Id>],
) -> impl View<ReorderState<Id>, ReorderMove<Id>, GenetCtx, Element = GenetElement> + use<Id>
where
    Id: Clone + Eq + Hash + 'static,
{
    reorderable_list_with(state, items, |item| {
        el::<_, ReorderState<Id>, ReorderMove<Id>>("span", item.label.clone())
            .attr("class", "reorder-label")
    })
}

pub fn reorderable_list_with<Id, Content, Render>(
    state: &mut ReorderState<Id>,
    items: &[ReorderItem<Id>],
    render: Render,
) -> impl View<ReorderState<Id>, ReorderMove<Id>, GenetCtx, Element = GenetElement>
+ use<Id, Content, Render>
where
    Id: Clone + Eq + Hash + 'static,
    Content: ViewSequence<ReorderState<Id>, ReorderMove<Id>, GenetCtx, GenetElement>,
    Render: Fn(&ReorderItem<Id>) -> Content,
{
    state.reconcile(items);
    let items = items.to_vec();
    let order: Vec<_> = items.iter().map(|item| item.id.clone()).collect();
    let len = items.len();
    let active = state.active.clone();
    let drag = state.drag.clone();
    let root_id = state.id.clone();
    let instructions_id = format!("{root_id}-instructions");

    let children: Vec<_> = items
        .iter()
        .cloned()
        .enumerate()
        .map(|(index, item)| {
            let content = render(&item);
            let is_active = active.as_ref() == Some(&item.id);
            let item_drag = drag.as_ref().filter(|drag| drag.id == item.id);
            let drop_before = drag.as_ref().is_some_and(|drag| {
                drag.destination != drag.origin
                    && drag.destination == index
                    && drag.destination < drag.origin
            });
            let drop_after = drag.as_ref().is_some_and(|drag| {
                drag.destination != drag.origin
                    && drag.destination == index
                    && drag.destination > drag.origin
            });
            let before = drop_before.then(|| drop_indicator::<Id>("before"));
            let after = drop_after.then(|| drop_indicator::<Id>("after"));
            let class = if item_drag.is_some() {
                "reorder-item dragging"
            } else if drop_before {
                "reorder-item drop-before"
            } else if drop_after {
                "reorder-item drop-after"
            } else {
                "reorder-item"
            };
            let row = el::<_, ReorderState<Id>, ReorderMove<Id>>(
                "li",
                (
                    before,
                    content,
                    el::<_, ReorderState<Id>, ReorderMove<Id>>(
                        "span",
                        format!("{} of {len}", index + 1),
                    )
                    .attr("class", "reorder-position")
                    .attr("aria-hidden", "true"),
                    after,
                    item_drag.and_then(|_| state.carry.cover()),
                ),
            )
            .attr("id", format!("{root_id}-item-{}", sanitize(&item.dom_id)))
            .attr("class", class)
            .attr("role", "listitem")
            .attr("tabindex", if is_active { "0" } else { "-1" })
            .attr("aria-describedby", instructions_id.clone())
            .attr(
                "aria-label",
                format!("{}, position {} of {len}", item.label, index + 1),
            );

            let place = Place {
                item: item.clone(),
                index,
                order: order.clone(),
            };
            let (pointed, hovered, focused) = (place.clone(), place.clone(), place.clone());
            let row = on_key(row, move |state: &mut ReorderState<Id>, event| {
                place.key(state, &event)
            });
            let row = on_focus(
                row,
                move |state: &mut ReorderState<Id>, event: FocusEvent| {
                    focused.focus(state, event.phase);
                },
            );
            let row = request_focus(row, is_active && state.focus_active);
            let row = on_hover(
                row,
                move |state: &mut ReorderState<Id>, event: HoverEvent| {
                    if hovered.has_hold(state) && state.carry.follows(&event) {
                        state.follow(event.local, event.size, hovered.order.len());
                    }
                },
            );
            let pointer = on_pointer(
                row,
                move |state: &mut ReorderState<Id>, event: PointerEvent| {
                    pointed.pointer(state, &event)
                },
            );
            (item.id, pointer)
        })
        .collect();

    let instructions = el::<_, ReorderState<Id>, ReorderMove<Id>>(
        "p",
        "Press Space or Enter to pick up an item. Use Arrow keys, Home, or End to move it. Press Space or Enter to drop, or Escape to cancel. Alt plus Arrow moves immediately. With a pointer, drag an item, or click it and then click where it should go.",
    )
    .attr("id", instructions_id)
    .attr("class", "reorder-instructions");
    let status = el::<_, ReorderState<Id>, ReorderMove<Id>>("p", state.announcement.clone())
        .attr("class", "reorder-status")
        .attr("role", "status")
        .attr("aria-live", "polite");
    el(
        "div",
        (
            instructions,
            status,
            el("ol", Keyed::new(children)).attr("class", "reorder-items"),
        ),
    )
    .attr("id", state.id.clone())
    .attr("class", "reorderable-list")
    .attr("role", "group")
    .attr("aria-label", state.label.clone())
}

/// An item and where it is in the list.
#[derive(Clone)]
struct Place<Id> {
    item: ReorderItem<Id>,
    index: usize,
    order: Vec<Id>,
}

impl<Id> Place<Id>
where
    Id: Clone + Eq,
{
    /// Whether this is the item on the move.
    fn has_hold(&self, state: &ReorderState<Id>) -> bool {
        state.dragged() == Some(&self.item.id)
    }

    fn begin(&self, state: &mut ReorderState<Id>) {
        if !self.has_hold(state) {
            state.begin(&self.item, self.index, &self.order);
        }
    }

    fn pointer(
        &self,
        state: &mut ReorderState<Id>,
        event: &PointerEvent,
    ) -> Option<ReorderMove<Id>> {
        let step = state.carry.pointer(event)?;
        event.prop.prevent_default();
        match step {
            CarryStep::Touched => {
                state.grab = event.local.1 / event.size.1.max(1.0);
                None
            },
            CarryStep::TakenUp => {
                self.begin(state);
                None
            },
            CarryStep::Moved => {
                self.begin(state);
                state.follow(event.local, event.size, self.order.len());
                None
            },
            CarryStep::PutDown => state.finish(),
            CarryStep::PutBack => {
                state.cancel();
                None
            },
        }
    }

    fn key(&self, state: &mut ReorderState<Id>, event: &KeyEvent) -> Option<ReorderMove<Id>> {
        let len = self.order.len();
        let navigation = ListNavigation::new(len);
        if event.mods.alt && !event.mods.ctrl && !event.mods.meta {
            let plain = KeyEvent::new(event.key.clone());
            let to = navigation.go(&plain, Some(self.index), |_| true)?;
            event.prevent_default();
            return self.move_at_once(state, to);
        }
        let moving = self.has_hold(state);
        let from = if moving { state.destination() } else { None };
        if let Some(to) = navigation.go(event, from.or(Some(self.index)), |_| true) {
            event.prevent_default();
            if moving {
                state.set_destination(to, len);
            } else {
                state.active = self.order.get(to).cloned();
                state.focus_active = true;
            }
            return None;
        }
        match event.key {
            Key::Named(NamedKey::Enter | NamedKey::Space) if !event.is_shortcut() => {
                event.prevent_default();
                if moving {
                    return state.finish();
                }
                self.begin(state);
            },
            Key::Named(NamedKey::Escape) if moving => {
                event.prevent_default();
                state.cancel();
            },
            _ => {},
        }
        None
    }

    fn move_at_once(&self, state: &mut ReorderState<Id>, to: usize) -> Option<ReorderMove<Id>> {
        state.cancel();
        state.active = Some(self.item.id.clone());
        state.focus_active = true;
        if to == self.index {
            return None;
        }
        state.announcement = format!(
            "Moved {} from position {} to {}",
            self.item.label,
            self.index + 1,
            to + 1
        );
        Some(ReorderMove {
            id: self.item.id.clone(),
            from: self.index,
            to,
        })
    }

    fn focus(&self, state: &mut ReorderState<Id>, phase: FocusPhase) {
        match phase {
            FocusPhase::Gained => {
                if state.drag.is_none() {
                    state.active = Some(self.item.id.clone());
                }
            },
            // Only a button that is held keeps hold of it from elsewhere.
            FocusPhase::Lost if self.has_hold(state) && state.carry != Carry::Dragged => {
                state.cancel();
                state.focus_active = false;
            },
            FocusPhase::Lost => {},
        }
    }
}

fn drop_indicator<Id>(
    position: &'static str,
) -> impl View<ReorderState<Id>, ReorderMove<Id>, GenetCtx, Element = GenetElement> + use<Id>
where
    Id: 'static,
{
    el::<_, ReorderState<Id>, ReorderMove<Id>>("span", "")
        .attr("class", "reorder-drop-indicator")
        .attr("data-position", position)
        .attr("aria-hidden", "true")
}

fn sanitize(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '-'
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "reorderable_list/tests.rs"]
mod tests;
