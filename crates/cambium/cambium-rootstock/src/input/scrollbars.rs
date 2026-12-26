use cambium::history::By;

use crate::meristem_bounds::RootView;
use crate::owned_layout::scrollbars::{ScrollAxis, ScrollbarHitPart};
use crate::{Host, ScrollTarget};

#[derive(Clone, Copy, Debug)]
pub(crate) struct ScrollbarDrag {
    pub(crate) target: ScrollTarget,
    pub(crate) axis: ScrollAxis,
    pub(crate) grab_offset: f32,
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub(crate) fn press_scrollbar(&mut self) -> bool {
        if !self.input_layout_is_displayed() {
            return false;
        }
        let (x, y) = self.s.cursor;
        let hit = {
            let (Some(runner), Some(layout)) = (self.s.runner.as_ref(), self.s.layout.as_ref())
            else {
                return false;
            };
            let dom = runner.dom();
            let dom_ref = dom.borrow();
            let view = crate::WindowDom::new(&dom_ref, runner.mount());
            layout.scrollbar_hit_at(&view, x, y)
        };
        let Some(hit) = hit else {
            return false;
        };
        let bar = hit.geometry;
        self.aim_at_scrolled(bar.target);
        self.handled_by(By::Scrollbar);
        let pos = bar.coordinate(x, y);
        let (thumb_start, thumb_len) = bar.thumb_span();
        match hit.part {
            ScrollbarHitPart::Thumb => {
                self.s.scrollbar_drag = Some(ScrollbarDrag {
                    target: bar.target,
                    axis: bar.axis,
                    grab_offset: pos - thumb_start,
                });
            },
            ScrollbarHitPart::TrackBefore | ScrollbarHitPart::TrackAfter => {
                if self.s.modifiers.shift {
                    let step = (bar.page_size * 0.85).max(48.0);
                    let next = match hit.part {
                        ScrollbarHitPart::TrackBefore => bar.offset - step,
                        ScrollbarHitPart::TrackAfter => bar.offset + step,
                        ScrollbarHitPart::Thumb => bar.offset,
                    };
                    self.apply_scrollbar_offset(bar.target, bar.axis, next);
                } else {
                    let next = bar.offset_for_thumb_start(pos - thumb_len * 0.5);
                    self.apply_scrollbar_offset(bar.target, bar.axis, next);
                    self.s.scrollbar_drag = Some(ScrollbarDrag {
                        target: bar.target,
                        axis: bar.axis,
                        grab_offset: thumb_len * 0.5,
                    });
                }
            },
        }
        self.s
            .scrollbar_fade
            .note(bar.target, crate::Instant::now());
        if let Some(window) = self.s.window.as_ref() {
            window.request_redraw();
        }
        true
    }

    pub(crate) fn drag_scrollbar(&mut self, x: f32, y: f32) -> bool {
        let Some(drag) = self.s.scrollbar_drag else {
            return false;
        };
        self.s.cursor = (x, y);
        self.aim_at_scrolled(drag.target);
        self.handled_by(By::Scrollbar);
        let next = {
            let (Some(runner), Some(layout)) = (self.s.runner.as_ref(), self.s.layout.as_ref())
            else {
                return true;
            };
            let dom = runner.dom();
            let dom_ref = dom.borrow();
            let view = crate::WindowDom::new(&dom_ref, runner.mount());
            let Some(bar) = layout.scrollbar_for(&view, drag.target, drag.axis) else {
                return true;
            };
            let pos = bar.coordinate(x, y);
            bar.offset_for_thumb_start(pos - drag.grab_offset)
        };
        self.apply_scrollbar_offset(drag.target, drag.axis, next);
        self.s
            .scrollbar_fade
            .note(drag.target, crate::Instant::now());
        if let Some(window) = self.s.window.as_ref() {
            window.request_redraw();
        }
        true
    }

    pub(crate) fn hover_scrollbars(&mut self, x: f32, y: f32) {
        let (hovered, track_target) = {
            let (Some(runner), Some(layout)) = (self.s.runner.as_ref(), self.s.layout.as_ref())
            else {
                return;
            };
            let dom = runner.dom();
            let dom_ref = dom.borrow();
            let view = crate::WindowDom::new(&dom_ref, runner.mount());
            let hovered = layout.hovered_scroll_containers(&view, x, y);
            let track_target = layout.scrollbar_hit_at(&view, x, y).map(|h| h.geometry.target);
            (hovered, track_target)
        };
        let mut redraw = false;
        if let Some(target) = track_target {
            self.s.scrollbar_fade.note(target, crate::Instant::now());
            redraw = true;
        }
        if hovered != self.s.hovered_scroll_targets {
            self.s.hovered_scroll_targets = hovered;
            redraw = true;
        }
        if redraw && let Some(window) = self.s.window.as_ref() {
            window.request_redraw();
        }
    }

    pub(crate) fn release_scrollbar(&mut self) -> bool {
        let Some(drag) = self.s.scrollbar_drag.take() else {
            return false;
        };
        self.aim_at_scrolled(drag.target);
        self.handled_by(By::Scrollbar);
        true
    }

    fn apply_scrollbar_offset(&mut self, target: ScrollTarget, axis: ScrollAxis, value: f32) {
        if let (Some(runner), Some(layout)) = (self.s.runner.as_ref(), self.s.layout.as_mut()) {
            let dom = runner.dom();
            let dom_ref = dom.borrow();
            let view = crate::WindowDom::new(&dom_ref, runner.mount());
            let _ = layout.set_scroll_offset(&view, target, axis, value);
        }
    }
}
