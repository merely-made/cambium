//! What a window paints, for whoever has to know which element painted it.
use super::*;
use crate::owned_layout::Content;

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// The commands of the window as it is laid out, and where in them the content of each element
    /// begins and ends.
    pub(crate) fn marked_commands(&mut self) -> Option<(Vec<PaintCmd>, Vec<Content>)> {
        let (width, height) = self.s.layout_size;
        let runner = self.s.runner.as_ref()?;
        let layout = self.s.layout.as_mut()?;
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
            layout.emit_marked_paint_list(&view, size, |key| source.leaf_commands(key));
        let envelope = PaintEnvelope::from_list(&list);
        Some((envelope.commands, marks))
    }
}
