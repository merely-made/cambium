//! Checks a window against WCAG 2.2 and ARIA. The rules are in `uxtree`; this finds out what the
//! published tree can't tell them, from the markup, the layout, the routes and the paint list.
use std::cell::RefCell;
use std::rc::Rc;

use layout_dom_api::LayoutDom as _;
use paint_list_api::{ColorF, PaintCmd};
use sprigging::RenderedLeaves;
pub use uxtree::conformance::{
    Contrast, Excused, Facts, Finding, Report, Rule, Seen, StateLook, Target, Unread, Waiver,
    Written,
};
pub use uxtree::envelope::TreeAddress;

use crate::meristem_bounds::RootView;
use crate::{AppCtx, Host, HostTree, OwnedLayout, WindowDom, project_semantics};

mod around;
mod canvas;
mod focus;
mod markup;
mod reach;
mod seen;
mod states;
#[cfg(test)]
mod tests;
mod window;
mod words;

use canvas::Canvas;
use seen::{Stretches, Text};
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
    part: Option<TreeAddress>,
    waivers: Vec<Waiver>,
    receipt: ConformanceReceipt,
}

/// What was painted, and where in it each element and each line of text is.
struct Painted {
    commands: Vec<PaintCmd>,
    canvas: Canvas,
    stretches: Stretches,
    texts: Vec<Text>,
}

impl<State, Logic, V, T> AppCtx<'_, State, Logic, V, T>
where
    T: HostTree<State>,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    /// Has the window or a `part` of it checked as soon as the hook is done.
    pub fn check_conformance(
        &mut self,
        part: Option<TreeAddress>,
        waivers: Vec<Waiver>,
    ) -> ConformanceReceipt {
        let receipt = ConformanceReceipt::default();
        self.checks.push(QueuedCheck {
            part,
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
    /// Checks the window as it is now, or a `part` of it with all that is in that. None as long
    /// as the window hasn't been laid out. What has gone has no nodes in its report.
    pub fn conformance(&mut self, part: Option<TreeAddress>, waivers: &[Waiver]) -> Option<Report> {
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
        let element = |(_, id): TreeAddress| said.dom_node(id.0).or(said.producer_of(id.0));
        let part_element = part.and_then(element);
        if part.is_some() && part_element.is_none() {
            return Some(Report::default());
        }
        let window = Window::new(&dom, layout, &said, part_element);

        let stops = runner.tab_stops();
        let (published, lost) = window.split(&stops);
        let mut still = self.still_layout(&window);
        let (contrasts, states, targets, crossings) =
            self.look_around(&window, &painted, &mut still, runner)?;
        let (states, states_in_part) = states.found(&window);
        let cut_off = reach::cut_off(&window, runner);
        let mut unread = words::cut(&window, runner, &cut_off);
        unread.extend(crossings.found());
        let mut facts = Facts {
            keys: markup::keys(&window),
            shown: Some(markup::shown(&window)),
            written: Some(markup::written(&window)),
            tab_stops: Some(published),
            lost_stops: lost,
            unrouted: Some(reach::unrouted(&window, runner, leaves)),
            states: Some(states),
            targets: Some(targets.found(&window, &cut_off)),
            cut_off: Some(reach::outermost(&window, &cut_off)),
            too_wide: reach::too_wide(&window),
            unread: Some(unread),
            ..Facts::default()
        };
        if states_in_part {
            facts.in_part.push(Rule::StateVisible);
        }
        if contrasts.in_part {
            facts.in_part.push(Rule::Contrast);
        }
        let stops: Vec<_> = stops
            .into_iter()
            .filter(|stop| window.asks_for(*stop))
            .collect();
        let mut contrasts = contrasts.found();
        if let Some(marks) = self.focus_marks(&window, &mut still, &stops) {
            contrasts.extend(marks.contrasts);
            facts.covered = Some(marks.covered);
            facts.unmarked = Some(marks.unmarked);
            if marks.in_part {
                facts.in_part.push(Rule::FocusVisible);
            }
        }
        facts.contrasts = Some(contrasts);
        let trees = std::slice::from_ref(&said.tree);
        Some(uxtree::conformance::inspect(
            said.tree.tree_id,
            trees,
            part,
            &facts,
            waivers,
        ))
    }

    fn painted(&mut self) -> Option<Painted> {
        let mut layout = self.s.layout.take()?;
        let painted = self.painted_with(&mut layout, &RenderedLeaves::new());
        self.s.layout = Some(layout);
        painted
    }

    /// What a layout of this window paints. Leaves are as they are on the screen, but for those
    /// that were `drawn` for this layout.
    fn painted_with(&self, layout: &mut OwnedLayout, drawn: &RenderedLeaves) -> Option<Painted> {
        let (commands, marks) = self.commands_with(layout, drawn)?;
        let (width, height) = self.s.layout_size;
        let clear = match self.options.app_frame_is_transparent() {
            true => ColorF::TRANSPARENT,
            false => ColorF::BLACK,
        };
        let canvas = Canvas::new(&commands, [width, height], clear);
        let (stretches, texts) = seen::stretches(&commands, &marks);
        Some(Painted {
            commands,
            canvas,
            stretches,
            texts,
        })
    }

    /// Answers what the app or a script asked to have checked. It waits for the first layout.
    pub(crate) fn check_what_was_asked(&mut self) {
        if self.s.layout.is_none() {
            return;
        }
        for asked in std::mem::take(&mut self.s.pending_checks) {
            *asked.receipt.0.borrow_mut() = self.conformance(asked.part, &asked.waivers);
        }
    }
}
