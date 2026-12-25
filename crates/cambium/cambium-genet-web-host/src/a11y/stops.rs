//! Where the browser's Tab comes into the mirror from the rest of the page. Inside, the app moves
//! the focus.
use cambium::FocusExit;
use web_sys::HtmlElement;

const NAME: &str = "tabindex";

/// The first and the last thing that Tab stops at in the app, or the mirror itself.
#[derive(Default)]
pub(super) struct Stops(Vec<HtmlElement>);

impl Stops {
    pub fn set(&mut self, ends: Vec<HtmlElement>) {
        for old in self.0.iter().filter(|old| !ends.contains(old)) {
            // One that can no longer have the focus has lost the attribute altogether.
            if old.has_attribute(NAME) {
                let _ = old.set_attribute(NAME, "-1");
            }
        }
        for end in &ends {
            if end.get_attribute(NAME).as_deref() != Some("0") {
                let _ = end.set_attribute(NAME, "0");
            }
        }
        self.0 = ends;
    }

    /// Tab goes out at one end. If the page has nothing else, it comes in again at the other.
    pub fn leave(&mut self, exit: FocusExit) {
        let next = match exit {
            FocusExit::Forward => self.0.first(),
            FocusExit::Backward => self.0.last(),
        };
        self.set(next.cloned().into_iter().collect());
    }
}
