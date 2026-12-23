use super::*;
use layout_dom_api::LayoutDom as _;

#[cfg(test)]
mod tests;

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub fn hit_at(&self, x: f32, y: f32) -> Option<NodeId> {
        let runner = self.s.runner.as_ref()?;
        let dom = runner.dom();
        let dom_ref = dom.borrow();
        let view = crate::WindowDom::new(&dom_ref, runner.mount());
        if self.s.native_receiving {
            self.s
                .displayed_input
                .as_ref()?
                .hit_at(x, y)
                .filter(|node| view.contains(*node))
        } else {
            self.s.layout.as_ref()?.hit_test(&view, x, y)
        }
    }

    pub fn layout(&self) -> Option<&crate::OwnedLayout> {
        self.s.layout.as_ref()
    }

    pub(crate) fn local_in(&self, node: NodeId) -> ((f32, f32), (f32, f32)) {
        self.input_local(node).unwrap_or(((0.0, 0.0), (0.0, 0.0)))
    }

    pub(crate) fn input_local(&self, node: NodeId) -> Option<((f32, f32), (f32, f32))> {
        if self.s.native_receiving {
            let runner = self.s.runner.as_ref()?;
            let dom = runner.dom();
            let dom = dom.borrow();
            let view = crate::WindowDom::new(&dom, runner.mount());
            if !view.contains(node) {
                return None;
            }
            return self
                .s
                .displayed_input
                .as_ref()?
                .local_in(node, self.s.cursor);
        }
        let local =
            self.s
                .runner
                .as_ref()
                .zip(self.s.layout.as_ref())
                .and_then(|(runner, layout)| {
                    let dom = runner.dom();
                    let dom_ref = dom.borrow();
                    let view = crate::WindowDom::new(&dom_ref, runner.mount());
                    layout.local_coordinates(&view, node, self.s.cursor)
                });
        Some(local.unwrap_or(((0.0, 0.0), (0.0, 0.0))))
    }

    pub(super) fn producer_admits_pointer(&self, node: NodeId) -> bool {
        let Some(runner) = self.s.runner.as_ref() else {
            return false;
        };
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, runner.mount());
        if self.s.native_receiving {
            view.contains(node)
                && self.s.displayed_input.as_ref().is_some_and(|displayed| {
                    displayed.admits_producer_pointer(node, self.s.cursor, &self.s.shared.producers)
                })
        } else {
            self.s.layout.as_ref().is_some_and(|layout| {
                layout.producer_admits_pointer(&view, node, self.s.cursor, &self.s.shared.producers)
            })
        }
    }

    pub(crate) fn input_layout_is_displayed(&self) -> bool {
        if !self.s.native_receiving {
            return true;
        }
        let Some((runner, layout)) = self.s.runner.as_ref().zip(self.s.layout.as_ref()) else {
            return false;
        };
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, runner.mount());
        self.s.displayed_input.as_ref().is_some_and(|displayed| {
            displayed.matches_dom(&view) && displayed.matches_layout(layout)
        })
    }

    fn input_caret(&self, node: NodeId) -> Option<VisualCaret> {
        let runner = self.s.runner.as_ref()?;
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, runner.mount());
        let (x, y) = self.s.cursor;
        if self.s.native_receiving {
            let displayed = self.s.displayed_input.as_ref()?;
            if !view.contains(node) || !displayed.matches_dom(&view) {
                return None;
            }
            displayed.caret_position(node, x, y)
        } else {
            self.s
                .layout
                .as_ref()?
                .caret_position_at_point(&view, node, x, y)
        }
    }

    /// A node and all that holds it, taken before a press can change the page.
    pub(super) fn path_from(&self, node: NodeId) -> Vec<NodeId> {
        let Some(runner) = self.s.runner.as_ref() else {
            return Vec::new();
        };
        let dom = runner.dom();
        let dom = dom.borrow();
        std::iter::successors(Some(node), |&node| dom.parent(node)).collect()
    }

    /// A press that focuses a field elsewhere, or none at all, leaves the caret where it was.
    pub(super) fn focused_text_is_on(&self, path: &[NodeId]) -> bool {
        let runner = self.s.runner.as_ref();
        let slot = runner.and_then(|runner| (self.hooks.focused_text)(runner));
        slot.is_some_and(|slot| path.contains(&slot.node))
    }

    pub(super) fn place_caret_at_cursor(&mut self) {
        let Some(runner) = self.s.runner.as_ref() else {
            return;
        };
        let Some(slot) = (self.hooks.focused_text)(runner) else {
            return;
        };
        let Some(caret) = self.input_caret(slot.node) else {
            return;
        };
        let Some(runner) = self.s.runner.as_mut() else {
            return;
        };
        runner.update(|state| {
            let input = (slot.get_mut)(state);
            let position = from_visual_caret(caret);
            input.apply(TextCommand::SetSelection(CaretSelection {
                anchor: position,
                focus: position,
            }));
        });
        self.s.text_drag = Some(slot.node);
    }

    pub fn drag_text_selection(&mut self) {
        let Some(drag_node) = self.s.text_drag else {
            return;
        };
        let Some(runner) = self.s.runner.as_ref() else {
            return;
        };
        let Some(slot) = (self.hooks.focused_text)(runner) else {
            self.s.text_drag = None;
            return;
        };
        if slot.node != drag_node {
            self.s.text_drag = None;
            return;
        }
        let Some(caret) = self.input_caret(slot.node) else {
            return;
        };
        let Some(runner) = self.s.runner.as_mut() else {
            return;
        };
        runner.update(|state| {
            let input = (slot.get_mut)(state);
            let anchor = input.caret_selection().anchor;
            input.apply(TextCommand::SetSelection(CaretSelection {
                anchor,
                focus: from_visual_caret(caret),
            }));
        });
        self.after_dispatch();
    }

    pub(super) fn focused_text_selection(&self) -> Option<(NodeId, CaretSelection)> {
        let runner = self.s.runner.as_ref()?;
        let slot = (self.hooks.focused_text)(runner)?;
        Some((slot.node, (slot.get)(runner.state()).caret_selection()))
    }

    pub(super) fn move_focused_text_visual(
        &mut self,
        press: &KeyPress,
        base: Option<(NodeId, CaretSelection)>,
    ) {
        if !self.input_layout_is_displayed() {
            return;
        }
        let word = press.modifiers.ctrl || press.modifiers.alt;
        let Some(movement) = press.caret_movement(word) else {
            return;
        };
        let Some((base_node, base_selection)) = base else {
            return;
        };
        let (Some(runner), Some(layout)) = (self.s.runner.as_mut(), self.s.layout.as_ref()) else {
            return;
        };
        let Some(slot) = (self.hooks.focused_text)(runner) else {
            return;
        };
        if slot.node != base_node {
            return;
        }
        let moved = {
            let dom = runner.dom();
            let dom_ref = dom.borrow();
            layout.selection_visual_move(
                &crate::WindowDom::new(&dom_ref, runner.mount()),
                slot.node,
                to_visual_selection(base_selection),
                movement,
                press.modifiers.shift,
            )
        };
        let Some(moved) = moved else {
            return;
        };
        runner.update(|state| {
            (slot.get_mut)(state).apply(TextCommand::SetSelection(from_visual_selection(moved)));
        });
    }

    pub fn wheel(&mut self, dx: f32, dy: f32) {
        let _trace = trace::InputSpan::start("wheel");
        if self.s.native_receiving && self.s.displayed_input.is_none() {
            return;
        }
        let raw_dy = dy;
        let (dx, dy) = wheel_axes(dx, dy, self.s.modifiers.shift);
        let hit = self.hit_at_cursor();
        let mut prevented = false;
        if let Some(node) = hit {
            if self.leaf_wheeled(node, (dx, dy)) {
                return;
            }
            let target = self
                .s
                .runner
                .as_ref()
                .and_then(|runner| runner.wheel_target(node));
            if let Some(target) = target
                && let Some((local, size)) = self.input_local(target)
            {
                if let Some(runner) = self.s.runner.as_mut() {
                    runner.dispatch_wheel(
                        node,
                        WheelEvent::new((dx, dy), local, size)
                            .with_modifiers(self.s.modifiers.into()),
                    );
                    prevented = runner.default_prevented();
                }
                self.after_dispatch();
            }
        }
        if prevented {
            return;
        }
        if self.s.modifiers.ctrl && raw_dy != 0.0 {
            self.step_ui_zoom(raw_dy < 0.0);
            self.after_dispatch();
            return;
        }
        if !self.input_layout_is_displayed() {
            return;
        }
        let (x, y) = self.s.cursor;
        let scrolled = if let (Some(runner), Some(layout)) =
            (self.s.runner.as_ref(), self.s.layout.as_mut())
        {
            let dom = runner.dom();
            let dom_ref = dom.borrow();
            let view = crate::WindowDom::new(&dom_ref, runner.mount());
            layout.scroll_at_target(&view, x, y, dx, dy)
        } else {
            None
        };
        if let Some(target) = scrolled {
            self.s.scrollbar_fade.note(target, crate::Instant::now());
            if let Some(window) = self.s.window.as_ref() {
                window.request_redraw();
            }
        }
    }
}
