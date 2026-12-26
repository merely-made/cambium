//! A button whose look is a drawn shape. The element stays an ordinary rectangle: that is what
//! can be pressed. The shape lies behind the label as a leaf, which the host paints from the
//! `--shape-*` properties of `shaped_button.css` and from what the button is doing.
use crate::ids::leaf_key;
use crate::{
    El, Focusable, GenetCtx, GenetElement, OnClick, OptionalAction, PointerClick, WithIds,
    clickable, el, with_ids,
};
use meristem::ViewSequence;

pub const SHAPED_BUTTON_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/shaped_button.css"));

/// Marks the leaf that is a button's shape. The host looks after leaves with this mark.
pub const BUTTON_SHAPE_ATTRIBUTE: &str = "data-cambium-button-shape";

/// Marks the label, which goes along when its button sinks.
pub const BUTTON_LABEL_ATTRIBUTE: &str = "data-cambium-button-label";

/// Makes a button look hovered, pressed or focused when it isn't: any of `hover`, `press` and `focus`.
/// It is for a catalog or a settings preview, and changes nothing but the drawing.
pub const BUTTON_SHOWS_ATTRIBUTE: &str = "data-cambium-button-shows";

/// What a button is for. A theme gives each kind a look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonKind {
    #[default]
    Ordinary,
    /// The one action a form or a dialog is there for.
    Primary,
    Toolbar,
}

impl ButtonKind {
    const fn class(self) -> &'static str {
        match self {
            Self::Ordinary => "shaped-button shaped-button-ordinary",
            Self::Primary => "shaped-button shaped-button-primary",
            Self::Toolbar => "shaped-button shaped-button-toolbar",
        }
    }
}

type Shape<State, Action> = WithIds<El<(), State, Action>>;
type Parts<Seq, State, Action> = (Shape<State, Action>, El<Seq, State, Action>);

/// A button with a drawn shape. It takes the same states as any other: `disabled` and `pressed`.
///
/// Leave at least 12px between two of them, since pointed ends run together when they are closer.
pub type ShapedButton<Seq, State, Action, F> =
    Focusable<OnClick<El<Parts<Seq, State, Action>, State, Action>, State, Action, F>>;

pub fn shaped_button<State, Action, OA, F>(
    kind: ButtonKind,
    label: impl Into<String>,
    handler: F,
) -> ShapedButton<String, State, Action, F>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
    shaped_button_with(kind, label.into(), handler)
}

pub fn shaped_button_with<Seq, State, Action, OA, F>(
    kind: ButtonKind,
    label: Seq,
    handler: F,
) -> ShapedButton<Seq, State, Action, F>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    let shape = el::<_, State, Action>("custom-leaf", ())
        .attr("key", leaf_key("shape"))
        .attr("class", "shaped-button-shape")
        .attr(BUTTON_SHAPE_ATTRIBUTE, "")
        .attr("aria-hidden", "true");
    let label = el::<_, State, Action>("span", label)
        .attr("class", "shaped-button-label")
        .attr(BUTTON_LABEL_ATTRIBUTE, "");
    let button = el::<_, State, Action>("button", (with_ids(shape), label));
    clickable(button.attr("class", kind.class()), handler)
}
