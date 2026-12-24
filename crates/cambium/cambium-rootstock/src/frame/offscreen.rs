//! A renderer admits a fixed number of letters in a frame, so a page scrolled inside a
//! pane sends the letters near the part in view and not the rest.

use paint_list_api::{
    ClipKind, LayoutPoint, LayoutRect, PaintCmd, PaintEnvelope, TransformKind, TransformSpec,
};

#[cfg(test)]
#[path = "offscreen/tests.rs"]
mod tests;

/// How many times its font size a letter may reach from its own position.
const REACH: f32 = 4.0;

/// The part in view in the current coordinates, or `None` where it is not known.
type View = Option<LayoutRect>;

pub(super) fn drop_letters(envelope: &mut PaintEnvelope) {
    let size = envelope.viewport.to_f32();
    let mut view: View = Some(LayoutRect::new(
        LayoutPoint::zero(),
        LayoutPoint::new(size.width, size.height),
    ));
    let mut outer: Vec<View> = Vec::new();
    let mut shadowed = false;
    envelope.commands.retain_mut(|command| {
        match command {
            PaintCmd::PushClip(clip) => {
                outer.push(view);
                view = match &clip.kind {
                    ClipKind::Rect(rect)
                    | ClipKind::RoundedRect {
                        rect,
                        clip_out: false,
                        ..
                    } => Some(view.map_or(*rect, |view| view.intersection_unchecked(rect))),
                    _ => view,
                };
            },
            PaintCmd::PushTransform(transform) => {
                outer.push(view);
                view = view.and_then(|view| before(transform, view));
            },
            PaintCmd::PushLayer(layer) => {
                outer.push(view);
                if !layer.filters.is_empty() {
                    view = None;
                }
            },
            PaintCmd::PopClip | PaintCmd::PopTransform | PaintCmd::PopLayer => {
                view = outer.pop().unwrap_or(None);
            },
            PaintCmd::PushShadow(_) => shadowed = true,
            PaintCmd::PopAllShadows => shadowed = false,
            PaintCmd::DrawText(run) if !shadowed && !run.glyphs.is_empty() => {
                let Some(view) = view else { return true };
                let near = view.inflate(run.font_size * REACH, run.font_size * REACH);
                run.glyphs.retain(|glyph| {
                    let LayoutPoint { x, y, .. } = glyph.point;
                    !(x < near.min.x || x > near.max.x || y < near.min.y || y > near.max.y)
                });
                return !run.glyphs.is_empty();
            },
            _ => {},
        }
        true
    });
}

/// `view` as it was before the transform, for one that only moves and scales.
fn before(spec: &TransformSpec, view: LayoutRect) -> View {
    let t = &spec.transform;
    let plain = spec.kind == TransformKind::Standard
        && [
            t.m12, t.m13, t.m14, t.m21, t.m23, t.m24, t.m31, t.m32, t.m34, t.m43,
        ]
        .into_iter()
        .all(|part| part == 0.0)
        && t.m44 == 1.0
        && t.m11 > 0.0
        && t.m22 > 0.0;
    let undo = |at: LayoutPoint| {
        LayoutPoint::new(
            (at.x - spec.origin.x - t.m41) / t.m11,
            (at.y - spec.origin.y - t.m42) / t.m22,
        )
    };
    plain
        .then(|| LayoutRect::new(undo(view.min), undo(view.max)))
        .filter(|view| view.is_finite())
}
