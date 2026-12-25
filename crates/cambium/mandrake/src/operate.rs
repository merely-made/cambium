//! What a script's steps have to know of a control before they use it, and how they use it.
use cambium::{Key, KeyEvent, Modifiers, NamedKey, Unavailable};
use cambium_rootstock::{
    A11yAction, A11yDispatch, A11yReceipt, A11yRejection, A11yRequest, A11yTarget, NodeId,
    ScrollAlign, cover,
};
use taproot::{
    AccessKitLookup, Control, SemanticLookup as _, SemanticNode, SemanticRequest, SemanticTarget,
    Standing,
};

use crate::{Ctx, Product};

type Placed = (f32, f32, f32, f32);

pub(crate) fn read_published<P: Product, R>(
    ctx: &Ctx<'_, P>,
    read: impl FnOnce(&[SemanticNode<'_>]) -> R,
) -> Option<R> {
    let projection = ctx.semantic_projection()?;
    let envelopes = ctx.semantic_envelopes(&projection).ok();
    let key = |id| envelopes.as_ref()?.authored_key(id);
    let lookup = AccessKitLookup::new(&projection.tree, |id| projection.dom_node(id))
        .with_authored_keys(&key);
    Some(read(&lookup.nodes()))
}

/// The element that a node is, or that it is drawn in.
fn element<P: Product>(ctx: &Ctx<'_, P>, target: SemanticTarget) -> Option<NodeId> {
    match target {
        SemanticTarget::Dom(node) => Some(node),
        SemanticTarget::Contributed(id) => ctx.semantic_projection()?.producer_of(id),
    }
}

pub(crate) fn standing<P: Product>(
    ctx: &Ctx<'_, P>,
    product: &P,
    target: SemanticTarget,
) -> Standing {
    let Some(node) = element::<P>(ctx, target) else {
        return Standing::default();
    };
    let seen = ctx.visible_rect(node).map(four);
    let (painted, seen, point) = match target {
        SemanticTarget::Dom(_) => {
            let painted = ctx.painted_rect(node).map(four);
            let place = seen.or(painted).unwrap_or_default();
            (painted, seen, product.target_point(ctx, node, place))
        },
        SemanticTarget::Contributed(id) => {
            let painted = ctx
                .semantic_projection()
                .and_then(|all| all.painted_place(id));
            let seen = painted.zip(seen).map(|(own, holder)| shared(own, holder));
            let [x, y, width, height] = seen.or(painted).unwrap_or_default();
            (painted, seen, (x + width * 0.5, y + height * 0.5))
        },
    };
    let dom = ctx.runner.dom();
    let dom = dom.borrow();
    let kept_away = ctx.runner.unavailable(node).map(|why| match why {
        Unavailable::Gone => "it has gone".to_owned(),
        Unavailable::Hidden => "it is hidden".to_owned(),
        Unavailable::Disabled => "it is disabled".to_owned(),
        Unavailable::Behind => {
            let dialog = ctx.runner.modal_scope();
            let dialog = dialog.map(|dialog| cover::describe(&*dom, dialog));
            format!("it lies behind {}", dialog.as_deref().unwrap_or("a dialog"))
        },
    });
    let hit = ctx.painted_hit(point.0, point.1);
    Standing {
        painted,
        seen,
        point,
        kept_away,
        covered_by: cover::covered_by(&*dom, node, hit),
    }
}

fn four((x, y, width, height): Placed) -> [f32; 4] {
    [x, y, width, height]
}

/// What two rectangles have in common, without a size when that is nothing.
fn shared(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let (left, top) = (a[0].max(b[0]), a[1].max(b[1]));
    let right = (a[0] + a[2]).min(b[0] + b[2]);
    let bottom = (a[1] + a[3]).min(b[1] + b[3]);
    [left, top, (right - left).max(0.0), (bottom - top).max(0.0)]
}

pub(crate) fn bring_into_view<P: Product>(ctx: &mut Ctx<'_, P>, target: SemanticTarget) {
    if let Some(node) = element::<P>(ctx, target) {
        ctx.scroll_into_view(node, ScrollAlign::Nearest);
    }
}

/// Selects all in the focused field and types over it.
pub(crate) fn type_over<P: Product>(ctx: &mut Ctx<'_, P>, text: &str) {
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    ctx.press_key(KeyEvent::with_mods(Key::Character("a".into()), ctrl));
    ctx.press_key(KeyEvent::new(match text {
        "" => Key::Named(NamedKey::Backspace),
        _ => Key::Character(text.into()),
    }));
}

pub(crate) fn request<P: Product>(
    ctx: &mut Ctx<'_, P>,
    control: &Control,
    request: &SemanticRequest,
) -> Result<A11yReceipt, String> {
    let action = match request {
        SemanticRequest::Click => A11yAction::Click,
        SemanticRequest::Focus => A11yAction::Focus,
        SemanticRequest::Expand => A11yAction::Expand,
        SemanticRequest::Collapse => A11yAction::Collapse,
        SemanticRequest::Increment => A11yAction::Increment,
        SemanticRequest::Decrement => A11yAction::Decrement,
        SemanticRequest::ShowContextMenu => A11yAction::ShowContextMenu,
        SemanticRequest::ScrollIntoView => A11yAction::ScrollIntoView(ScrollAlign::Nearest),
        SemanticRequest::SetValue(text) if control.takes_text => A11yAction::SetText(text.clone()),
        SemanticRequest::SetValue(number) => match number.trim().parse() {
            Ok(number) => A11yAction::SetValue(number),
            Err(_) => return Err("it takes a number".into()),
        },
    };
    let target = match control.target {
        SemanticTarget::Dom(node) => A11yTarget::Node(node),
        SemanticTarget::Contributed(id) => {
            let projection = ctx.semantic_projection();
            let produced = projection.and_then(|all| all.produced_action(id).cloned());
            A11yTarget::Produced(produced.ok_or("it has no action of its own")?)
        },
    };
    Ok(ctx.queue_a11y(A11yRequest::new(action, target)))
}

pub(crate) fn in_words(answer: A11yDispatch) -> Result<(), String> {
    let why = match answer {
        A11yDispatch::Handled | A11yDispatch::Unchanged => return Ok(()),
        A11yDispatch::Unhandled => "nothing took it",
        A11yDispatch::ProducerDeclined => "what draws it declined",
        A11yDispatch::Rejected(why) => match why {
            A11yRejection::Unavailable => "it can't be used now",
            A11yRejection::TargetAbsent | A11yRejection::StaleTarget => "it isn't there any more",
            A11yRejection::Cancelled => "it was called off",
            A11yRejection::Disabled => "it is disabled",
            A11yRejection::Unsupported => "it doesn't offer that",
            A11yRejection::InvalidValue => "it doesn't take that value",
        },
    };
    Err(why.into())
}
