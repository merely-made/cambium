use crate::{El, el};

pub const FACE_CLASS: &str = "face";

pub fn face<State: 'static, Action: 'static>(url: String) -> El<(), State, Action> {
    el("img", ())
        .attr("class", FACE_CLASS)
        .attr("src", url)
        .attr("alt", "")
        .attr("aria-hidden", "true")
}
