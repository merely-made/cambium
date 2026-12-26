//! The caret and the selection of the field that has the focus.
use super::*;
use crate::WindowDom;
use crate::input_types::Modifiers;
use crate::owned_layout::{CaretStep, PlacedText, PressUnit};
use cambium::history::TypedInto;
use cambium::{CaretMove, KeyEvent, SharedClipboard, TextInput};
use layout_dom_api::LayoutDom as _;
use std::borrow::Cow;

/// A press in a field that is still held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TextDrag {
    node: NodeId,
    unit: PressUnit,
    /// What the press took hold of. A drag never gives that up.
    held: VisualSelection,
}

/// How far across a caret wants to stand, for as long as nothing else moves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TextGoal {
    node: NodeId,
    selection: CaretSelection,
    across: f32,
}

/// Where a key sends the caret, found before the field has seen the key.
pub(super) struct CaretPlan {
    node: NodeId,
    from: CaretSelection,
    /// The field stands at an end of its text, so it can't show that it took the key.
    at_an_end: bool,
    commands: Vec<TextCommand>,
    across: Option<f32>,
}

impl TextDrag {
    fn to(&self, reached: VisualSelection) -> VisualSelection {
        let (start, end) = (self.held.anchor, self.held.focus);
        if reached.anchor.byte < start.byte {
            VisualSelection {
                anchor: end,
                focus: reached.anchor,
            }
        } else {
            VisualSelection {
                anchor: start,
                focus: if reached.focus.byte > end.byte {
                    reached.focus
                } else {
                    end
                },
            }
        }
    }
}

/// Which way a key moves a caret by what is painted. None for keys that go by the text alone.
fn caret_step(key: NamedKey, modifiers: Modifiers, page: f32, rtl: bool) -> Option<CaretStep> {
    let word = modifiers.ctrl || modifiers.alt;
    let right = key == NamedKey::ArrowRight;
    Some(match key {
        // As on macOS.
        NamedKey::ArrowLeft | NamedKey::ArrowRight if modifiers.meta => {
            CaretStep::LineEdge { end: right != rtl }
        },
        _ if word || modifiers.meta => return None,
        NamedKey::ArrowLeft | NamedKey::ArrowRight => CaretStep::Across { right },
        NamedKey::ArrowUp => CaretStep::Lines {
            down: false,
            page: 0.0,
        },
        NamedKey::ArrowDown => CaretStep::Lines {
            down: true,
            page: 0.0,
        },
        NamedKey::PageUp => CaretStep::Lines { down: false, page },
        NamedKey::PageDown => CaretStep::Lines { down: true, page },
        NamedKey::Home => CaretStep::LineEdge { end: false },
        NamedKey::End => CaretStep::LineEdge { end: true },
        _ => return None,
    })
}

/// Whether some of a text may run from right to left: a letter of such a script or a mark that
/// turns the direction.
fn may_turn(text: &str) -> bool {
    text.chars().any(|character| {
        matches!(character as u32,
            0x0590..=0x08FF
            | 0x200F | 0x202B | 0x202E | 0x2067
            | 0xFB1D..=0xFDFF
            | 0xFE70..=0xFEFF
            | 0x1_0800..=0x1_0FFF
            | 0x1_E800..=0x1_EFFF)
    })
}

/// Whether what is typed goes into a field that hides its text.
pub(super) fn focus_is_secret<State>(runner: &impl crate::HostTree<State>) -> bool {
    let Some(node) = runner.focus() else {
        return false;
    };
    let dom = runner.dom();
    let dom = dom.borrow();
    dom.attributes(node)
        .any(|attribute| match &*attribute.name.local {
            cambium::SECRET_ATTRIBUTE => true,
            "type" => attribute.value.eq_ignore_ascii_case("password"),
            _ => false,
        })
}

/// What is typed goes into this now.
pub(super) fn typed_into<State>(runner: &impl crate::HostTree<State>) -> TypedInto {
    let Some(node) = runner.focus() else {
        return TypedInto::Nothing;
    };
    if focus_is_secret(runner) {
        return TypedInto::Secret;
    }
    let dom = runner.dom();
    let role = genet_render::a11y::document_role(&*dom.borrow(), node).aria_token();
    if role.is_some_and(cambium::holds_text) {
        TypedInto::Field
    } else {
        TypedInto::Nothing
    }
}

/// Lets a key reach the clipboard. From a field that hides its text nothing gets there: an app
/// may do the hiding itself, without telling the field, which then would copy the text.
pub(crate) fn with_clipboard<State>(
    event: KeyEvent,
    clipboard: Option<&SharedClipboard>,
    runner: &impl crate::HostTree<State>,
) -> KeyEvent {
    match clipboard {
        Some(clipboard) if focus_is_secret(runner) => {
            event.with_clipboard(clipboard.without_writing())
        },
        Some(clipboard) => event.with_clipboard(clipboard.clone()),
        None => event,
    }
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub(super) fn focused_text_selection(&self) -> Option<(NodeId, CaretSelection)> {
        let runner = self.s.runner.as_ref()?;
        let slot = (self.hooks.focused_text)(runner)?;
        Some((slot.node, (slot.get)(runner.state()).caret_selection()))
    }

    /// A press that focuses a field elsewhere, or none at all, leaves the caret where it was.
    pub(super) fn focused_text_is_on(&self, path: &[NodeId]) -> bool {
        self.focused_text_selection()
            .is_some_and(|(node, _)| path.contains(&node))
    }

    /// What a press at the pointer takes hold of in a field.
    pub(super) fn text_at_cursor(
        &self,
        node: NodeId,
        input: &TextInput,
        unit: PressUnit,
    ) -> Option<VisualSelection> {
        let runner = self.s.runner.as_ref()?;
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = WindowDom::new(&dom, runner.mount());
        let value = input.shown_text();
        let unit = match unit {
            PressUnit::Word if input.is_secret() => PressUnit::Paragraph,
            unit => unit,
        };
        let at = |caret| VisualSelection {
            anchor: caret,
            focus: caret,
        };
        let (x, y) = self.s.cursor;
        if self.s.native_receiving {
            let displayed = self.s.displayed_input.as_ref()?;
            if !view.contains(node) || !displayed.matches_dom(&view) {
                return None;
            }
            let placed = displayed.placed_text(node, &value).and_then(|text| {
                let (x, y) = displayed.text_point(node, x, y)?;
                text.held_at(x, y, unit)
            });
            placed.or_else(|| displayed.caret_position(node, x, y).map(at))
        } else {
            let layout = self.s.layout.as_ref()?;
            let placed = layout.placed_text(&view, node, &value).and_then(|text| {
                let (x, y) = layout.text_point(&view, node, x, y);
                text.held_at(x, y, unit)
            });
            placed.or_else(|| layout.caret_position_at_point(&view, node, x, y).map(at))
        }
    }

    /// Puts the caret under the pointer, or selects the word or paragraph there. With Shift the
    /// selection `before` the press grows to the pointer instead.
    pub(super) fn place_caret_at_cursor(
        &mut self,
        unit: PressUnit,
        before: Option<(NodeId, CaretSelection)>,
    ) {
        let Some(runner) = self.s.runner.as_ref() else {
            return;
        };
        let Some(slot) = (self.hooks.focused_text)(runner) else {
            return;
        };
        let grows = before.filter(|(node, _)| self.s.modifiers.shift && *node == slot.node);
        let unit = if grows.is_some() {
            PressUnit::Place
        } else {
            unit
        };
        let Some(held) = self.text_at_cursor(slot.node, (slot.get)(runner.state()), unit) else {
            return;
        };
        let held = match grows {
            Some((_, before)) => VisualSelection {
                anchor: to_visual_caret(before.anchor),
                focus: held.focus,
            },
            None => held,
        };
        self.select_text(&slot, held);
        self.s.text_drag = Some(TextDrag {
            node: slot.node,
            unit,
            held: match unit {
                PressUnit::Place => VisualSelection {
                    anchor: held.anchor,
                    focus: held.anchor,
                },
                _ => held,
            },
        });
    }

    pub fn drag_text_selection(&mut self) {
        let Some(drag) = self.s.text_drag else {
            return;
        };
        let Some(runner) = self.s.runner.as_ref() else {
            return;
        };
        let slot = (self.hooks.focused_text)(runner).filter(|slot| slot.node == drag.node);
        let Some(slot) = slot else {
            self.s.text_drag = None;
            return;
        };
        let reached = self.text_at_cursor(drag.node, (slot.get)(runner.state()), drag.unit);
        let Some(reached) = reached else {
            return;
        };
        self.aim(drag.node);
        self.handled_by(By::Caret);
        self.select_text(&slot, drag.to(reached));
        self.after_dispatch();
    }

    fn select_text(&mut self, slot: &crate::FocusedTextSlot<State>, selection: VisualSelection) {
        if let Some(runner) = self.s.runner.as_mut() {
            let selection = from_visual_selection(selection);
            runner.update(|state| {
                (slot.get_mut)(state).apply(TextCommand::SetSelection(selection));
            });
        }
    }

    pub(super) fn plan_caret(&self, press: &KeyPress) -> Option<CaretPlan> {
        let Key::Named(key) = press.key else {
            return None;
        };
        let modifiers = press.modifiers;
        let across = matches!(key, NamedKey::ArrowLeft | NamedKey::ArrowRight);
        let word = across && (modifiers.ctrl || modifiers.alt) && !modifiers.meta;
        if !word && caret_step(key, modifiers, 0.0, false).is_none() {
            return None;
        }
        if !self.input_layout_is_displayed() {
            return None;
        }
        let (runner, layout) = self.s.runner.as_ref().zip(self.s.layout.as_ref())?;
        let slot = (self.hooks.focused_text)(runner)?;
        let input = (slot.get)(runner.state());
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = WindowDom::new(&dom, runner.mount());
        if input.composition().is_some() || super::leaf::disabled(&view, slot.node) {
            return None;
        }
        let rtl = layout.reads_right_to_left(slot.node);
        let base = input.caret_selection();
        let extend = modifiers.shift;
        let value: Cow<'_, str> = input.shown_text();
        let at_an_end = across && [0, value.len()].contains(&base.focus.byte);
        if word {
            // The field moves by words of its text. To the eye they run the other way here.
            let movement = if key == NamedKey::ArrowLeft {
                CaretMove::WordRight
            } else {
                CaretMove::WordLeft
            };
            return rtl.then(|| CaretPlan {
                node: slot.node,
                from: base,
                at_an_end,
                commands: vec![
                    TextCommand::SetSelection(base),
                    TextCommand::Move { movement, extend },
                ],
                across: None,
            });
        }
        if across && !modifiers.meta && !rtl && !may_turn(&value) {
            return None;
        }
        let page = layout
            .content_on_screen(&view, slot.node)
            .map_or(0.0, |(_, [_, top, _, bottom])| bottom - top);
        let step = caret_step(key, modifiers, page, rtl)?;
        let goal = self
            .s
            .text_goal
            .filter(|goal| goal.node == slot.node && goal.selection == base)
            .map(|goal| goal.across);
        let text: PlacedText<'_> = layout.placed_text(&view, slot.node, &value)?;
        let moved = text.moved(to_visual_selection(base), step, extend, goal)?;
        Some(CaretPlan {
            node: slot.node,
            from: base,
            at_an_end,
            commands: vec![TextCommand::SetSelection(from_visual_selection(
                moved.selection,
            ))],
            across: moved.across,
        })
    }

    /// Moves the caret as planned if the field took the key for a move. An app may use the same
    /// key for something else, such as going through a list of suggestions.
    pub(super) fn follow_plan(&mut self, plan: CaretPlan) {
        let Some(runner) = self.s.runner.as_mut() else {
            return;
        };
        let Some(slot) = (self.hooks.focused_text)(runner).filter(|slot| slot.node == plan.node)
        else {
            return;
        };
        let stayed = (slot.get)(runner.state()).caret_selection() == plan.from;
        if stayed && !plan.at_an_end {
            return;
        }
        if let Some(draft) = self.s.draft.as_mut() {
            draft.moved_caret();
        }
        runner.update(|state| {
            let input = (slot.get_mut)(state);
            for command in plan.commands {
                input.apply(command);
            }
        });
        self.s.text_goal = plan.across.map(|across| TextGoal {
            node: slot.node,
            selection: (slot.get)(runner.state()).caret_selection(),
            across,
        });
    }
}

#[cfg(test)]
pub(super) mod tests;
