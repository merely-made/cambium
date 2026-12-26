//! How much of the window something that opens over the rest has.
use super::*;

type Rect = (f32, f32, f32, f32);
/// Where something begins along one axis, and how long it is.
type Stretch = (f32, f32);

pub(crate) struct Room {
    /// Where it can be seen.
    pub seen: Rect,
    /// The window, and each box that cuts it off. Scrolling changes none of them.
    pub by: Vec<Rect>,
}

impl OwnedLayout {
    /// What the boxes around an element with an absolute position leave it of the window. One that
    /// doesn't show it yet, which `near` says for each axis, has to be scrolled to first. It counts
    /// as if all of it showed.
    pub(crate) fn room_around<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        node: NodeId,
        near: [Stretch; 2],
    ) -> Room {
        let window = (0.0, 0.0, self.viewport.0, self.viewport.1);
        let mut by = vec![window];
        let mut seen = None;
        let mut in_flow = false;
        let mut around = dom.parent(node);
        while let Some(at) = around {
            let position = self.computed_value(at, "position");
            let position = position.as_deref().unwrap_or("static");
            // A box doesn't cut off what is placed by something further out.
            if in_flow || position != "static" {
                if let Some(clip) = self.content_clip(dom, at) {
                    seen = Some(seen.map_or(clip, |seen| shown(seen, clip, near)));
                    by.extend(self.page_rect(at));
                }
                if position == "fixed" {
                    break;
                }
                in_flow = position != "absolute";
            }
            around = dom.parent(at);
        }
        let seen = seen.map_or(window, |seen| shown(seen, window, near));
        Room { seen, by }
    }
}

/// What a box shows of another one in it, along each axis.
fn shown((x, y, width, height): Rect, by: Rect, near: [Stretch; 2]) -> Rect {
    let part = |(from, size): Stretch, (by, by_size): Stretch, (near, near_size): Stretch| {
        let start = from.max(by);
        let size_left = (from + size).min(by + by_size) - start;
        let shows = near < by + by_size && near + near_size > by;
        if shows && size_left > 0.0 {
            (start, size_left)
        } else {
            (from, size)
        }
    };
    let (x, width) = part((x, width), (by.0, by.2), near[0]);
    let (y, height) = part((y, height), (by.1, by.3), near[1]);
    (x, y, width, height)
}
