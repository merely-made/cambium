//! Checks a window against WCAG 2.2 and ARIA. The rules are in `uxtree`; this finds out what the
//! published tree can't tell them, from the markup, the layout, the routes and the paint list.
use std::cell::RefCell;
use std::rc::Rc;

use layout_dom_api::LayoutDom as _;
use paint_list_api::{ColorF, PaintCmd};
pub use uxtree::conformance::{
    Contrast, Excused, Facts, Finding, Report, Rule, Seen, Target, Waiver, Written,
};

use crate::meristem_bounds::RootView;
use crate::owned_layout::Content;
use crate::{AppCtx, Host, HostTree, WindowDom, project_semantics};

mod canvas;
mod markup;
mod reach;
mod seen;
#[cfg(test)]
mod tests;
mod window;

use canvas::Canvas;
use window::Window;

/// Where the answer to `AppCtx::check_conformance` arrives, once the window is laid out.
#[derive(Clone, Default)]
pub struct ConformanceReceipt(Rc<RefCell<Option<Report>>>);

impl ConformanceReceipt {
    /// The report, once.
    pub fn take(&self) -> Option<Report> {
        self.0.borrow_mut().take()
    }
}

pub(crate) struct QueuedCheck {
    waivers: Vec<Waiver>,
    receipt: ConformanceReceipt,
}

/// What was painted, and where in it the content of each element is.
struct Painted {
    commands: Vec<PaintCmd>,
    marks: Vec<Content>,
    canvas: Canvas,
}

impl<State, Logic, V, T> AppCtx<'_, State, Logic, V, T>
where
    T: HostTree<State>,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    /// Has the window checked as soon as the hook is done.
    pub fn check_conformance(&mut self, waivers: Vec<Waiver>) -> ConformanceReceipt {
        let receipt = ConformanceReceipt::default();
        self.checks.push(QueuedCheck {
            waivers,
            receipt: receipt.clone(),
        });
        receipt
    }
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// Checks the window as it is now. None as long as it hasn't been laid out.
    pub fn conformance(&mut self, waivers: &[Waiver]) -> Option<Report> {
        self.s.layout.as_ref()?;
        let (width, height) = self.s.layout_size;
        self.relayout(width, height);
        let painted = self.painted()?;
        let runner = self.s.runner.as_ref()?;
        let layout = self.s.layout.as_ref()?;
        let shared = runner.dom();
        let shared = shared.borrow();
        let dom = WindowDom::new(&shared, runner.mount());
        let focus = runner.focus().map(|node| dom.opaque_id(node));
        let (leaves, producers) = (&self.s.shared.leaves, &self.s.shared.producers);
        let said = project_semantics(&dom, layout, leaves, producers, focus);
        let window = Window::new(&dom, layout, &said);

        let (stretches, texts) = seen::stretches(&painted);
        let stops = runner.tab_stops();
        let (published, lost) = window.split(&stops);
        let mut facts = Facts {
            keys: markup::keys(&window),
            shown: Some(markup::shown(&window)),
            written: Some(markup::written(&window)),
            tab_stops: Some(published),
            lost_stops: lost,
            unrouted: Some(reach::unrouted(&window, runner, leaves)),
            covered: Some(reach::covered(&window, &painted.canvas, &stretches, &stops)),
            targets: Some(reach::targets(&window, runner)),
            ..Facts::default()
        };
        let (contrasts, all) = seen::contrasts(&window, &painted, &stretches, texts);
        facts.contrasts = Some(contrasts);
        if !all {
            facts.in_part.push(Rule::Contrast);
        }
        let trees = std::slice::from_ref(&said.tree);
        Some(uxtree::conformance::inspect(
            said.tree.tree_id,
            trees,
            &facts,
            waivers,
        ))
    }

    fn painted(&mut self) -> Option<Painted> {
        let (commands, marks) = self.marked_commands()?;
        let (width, height) = self.s.layout_size;
        let clear = match self.options.app_frame_is_transparent() {
            true => ColorF::TRANSPARENT,
            false => ColorF::BLACK,
        };
        let canvas = Canvas::new(&commands, [width, height], clear);
        Some(Painted {
            commands,
            marks,
            canvas,
        })
    }

    /// Answers what the app or a script asked to have checked. It waits for the first layout.
    pub(crate) fn check_what_was_asked(&mut self) {
        if self.s.layout.is_none() {
            return;
        }
        for asked in std::mem::take(&mut self.s.pending_checks) {
            *asked.receipt.0.borrow_mut() = self.conformance(&asked.waivers);
        }
    }
}
