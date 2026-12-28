//! What a window paints, for whoever has to know which element painted it.
use sprigging::RenderedLeaves;

use super::*;
use crate::OwnedLayout;
use crate::owned_layout::Content;

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// The commands of the window in one of its layouts, and where in them the content of each
    /// element begins and ends.
    pub(crate) fn commands_with(
        &self,
        layout: &mut OwnedLayout,
        drawn: &RenderedLeaves,
    ) -> Option<(Vec<PaintCmd>, Vec<Content>)> {
        let (width, height) = self.s.layout_size;
        let runner = self.s.runner.as_ref()?;
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, runner.mount());
        let source = SpriggingSource {
            rendered: &self.s.shared.rendered,
            producers: &self.s.shared.producers,
            portable: None,
        };
        let size = DeviceIntSize::new(width as i32, height as i32);
        let (list, marks) =
            layout.emit_marked_paint_list(&view, size, |key| match drawn.get(key) {
                Some(drawn) => Some(drawn.to_vec()),
                None => source.leaf_commands(key, &mut Vec::new()),
            });
        let envelope = PaintEnvelope::from_list(&list);
        Some((envelope.commands, marks))
    }
}
