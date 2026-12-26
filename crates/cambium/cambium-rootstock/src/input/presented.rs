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
            self.shown_at(x, y).filter(|node| view.contains(*node))
        } else {
            self.s.layout.as_ref()?.hit_test(&view, x, y)
        }
    }

    /// What the frame on screen shows at a place, which may be gone from the page since.
    pub(super) fn shown_at(&self, x: f32, y: f32) -> Option<NodeId> {
        let displayed = self.s.displayed_input.as_ref();
        displayed.filter(|_| self.s.native_receiving)?.hit_at(x, y)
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

    /// Where the pointer is in the area that an element moves in: the nearest marked one around
    /// it, or the window.
    pub(crate) fn pointer_area(&self, node: NodeId) -> Option<cambium::PointerArea> {
        let runner = self.s.runner.as_ref()?;
        let marked = cambium::pointer_area(&runner.dom().borrow(), node);
        let (local, size) = match marked {
            Some(area) => self.input_local(area)?,
            None => (self.s.cursor, self.s.layout.as_ref()?.viewport()),
        };
        (size.0 > 0.0 && size.1 > 0.0).then_some(cambium::PointerArea { local, size })
    }

    /// What a handler on this element hears of the pointer where it is now.
    pub(super) fn pointer_event(&self, phase: PointerPhase, node: NodeId) -> Option<PointerEvent> {
        let (local, size) = self.input_local(node)?;
        let event = PointerEvent::new(phase, local, size)
            .with_area(self.pointer_area(node))
            .with_pointer_id(self.s.pointer_id)
            .with_modifiers(self.s.modifiers.into());
        Some(event)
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

    /// A node and all that holds it, taken before a press can change the page.
    pub(super) fn path_from(&self, node: NodeId) -> Vec<NodeId> {
        let Some(runner) = self.s.runner.as_ref() else {
            return Vec::new();
        };
        let dom = runner.dom();
        let dom = dom.borrow();
        std::iter::successors(Some(node), |&node| dom.parent(node)).collect()
    }

    pub fn wheel_at(&mut self, x: f32, y: f32, dx: f32, dy: f32) {
        self.s.cursor = (x, y);
        self.s.pointer = PointerPlace::Inside;
        self.wheel(dx, dy);
    }

    pub fn wheel(&mut self, dx: f32, dy: f32) {
        self.recorded(Route::Pointer, Step::Wheel { turns: 1 }, |host| {
            host.turn_wheel(dx, dy);
        });
    }

    fn turn_wheel(&mut self, dx: f32, dy: f32) {
        self.s.touch.clear_inertia();
        if self.s.native_receiving && self.s.displayed_input.is_none() {
            self.stopped(Stop::NotShown);
            return;
        }
        let raw_dy = dy;
        let (dx, dy) = wheel_axes(dx, dy, self.s.modifiers.shift);
        let hit = self.hit_at_cursor();
        let mut prevented = false;
        if let Some(node) = hit {
            self.aim(node);
            if self.leaf_wheeled(node, (dx, dy)) {
                self.handled_by(By::Leaf);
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
                self.aim_anew(target);
                if let Some(runner) = self.s.runner.as_mut() {
                    runner.dispatch_wheel(
                        node,
                        WheelEvent::new((dx, dy), local, size)
                            .with_modifiers(self.s.modifiers.into()),
                    );
                    prevented = runner.default_prevented();
                }
                self.note_dispatch(target, By::View);
                self.after_dispatch();
            }
        }
        if prevented {
            return;
        }
        if self.s.modifiers.ctrl && raw_dy != 0.0 {
            self.step_ui_zoom(raw_dy < 0.0);
            self.handled_by(By::Zoom);
            self.after_dispatch();
            return;
        }
        if !self.input_layout_is_displayed() {
            self.stopped(Stop::NotShown);
            return;
        }
        let (x, y) = self.s.cursor;
        let scrolled = if let (Some(runner), Some(layout)) =
            (self.s.runner.as_ref(), self.s.layout.as_mut())
        {
            let dom = runner.dom();
            let dom_ref = dom.borrow();
            let view = crate::WindowDom::new(&dom_ref, runner.mount());
            let in_use = |node| runner.unavailable(node) != Some(cambium::Unavailable::Behind);
            layout.scroll_at_target(&view, (x, y), (dx, dy), in_use)
        } else {
            None
        };
        if let Some(target) = scrolled {
            self.aim_at_scrolled(target);
            self.handled_by(By::Scrolling);
            self.s.scrollbar_fade.note(target, crate::Instant::now());
            if let Some(window) = self.s.window.as_ref() {
                window.request_redraw();
            }
        }
    }
}
