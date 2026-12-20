use crate::pod::GenetElement;
use crate::{El, GenetCtx, el};
use meristem::ViewSequence;

pub fn overlay_at<Seq, State, Action>(x: f32, y: f32, content: Seq) -> El<Seq, State, Action>
where
    State: 'static,
    Action: 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    el::<_, State, Action>("div", content).attr(
        "style",
        format!("position: absolute; left: {x}px; top: {y}px;"),
    )
}

pub fn overlay_rect<Seq, State, Action>(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    content: Seq,
) -> El<Seq, State, Action>
where
    State: 'static,
    Action: 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    el::<_, State, Action>("div", content).attr(
        "style",
        format!(
            "position: absolute; left: {x}px; top: {y}px; width: {width}px; height: {height}px;"
        ),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Below,
    Above,
    RightOf,
    LeftOf,
}

pub fn anchor_point(
    trigger: (f32, f32, f32, f32),
    popup: (f32, f32),
    placement: Placement,
) -> (f32, f32) {
    let (tx, ty, tw, th) = trigger;
    let (pw, ph) = popup;
    match placement {
        Placement::Below => (tx, ty + th),
        Placement::Above => (tx, ty - ph),
        Placement::RightOf => (tx + tw, ty),
        Placement::LeftOf => (tx - pw, ty),
    }
}

pub fn anchor_point_clamped(
    trigger: (f32, f32, f32, f32),
    popup: (f32, f32),
    placement: Placement,
    bounds: (f32, f32, f32, f32),
) -> (f32, f32) {
    let (pw, ph) = popup;
    let (bx0, by0, bx1, by1) = bounds;
    let placement = match placement {
        Placement::RightOf if anchor_point(trigger, popup, Placement::RightOf).0 + pw > bx1 => {
            Placement::LeftOf
        },
        Placement::LeftOf if anchor_point(trigger, popup, Placement::LeftOf).0 < bx0 => {
            Placement::RightOf
        },
        Placement::Below if anchor_point(trigger, popup, Placement::Below).1 + ph > by1 => {
            Placement::Above
        },
        Placement::Above if anchor_point(trigger, popup, Placement::Above).1 < by0 => {
            Placement::Below
        },
        p => p,
    };
    let (x, y) = anchor_point(trigger, popup, placement);
    let x = x.clamp(bx0, (bx1 - pw).max(bx0));
    let y = y.clamp(by0, (by1 - ph).max(by0));
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_point_per_placement() {
        let trigger = (100.0, 50.0, 80.0, 20.0);
        let popup = (40.0, 30.0);

        assert_eq!(
            anchor_point(trigger, popup, Placement::Below),
            (100.0, 70.0)
        );
        assert_eq!(
            anchor_point(trigger, popup, Placement::Above),
            (100.0, 20.0)
        );
        assert_eq!(
            anchor_point(trigger, popup, Placement::RightOf),
            (180.0, 50.0)
        );
        assert_eq!(
            anchor_point(trigger, popup, Placement::LeftOf),
            (60.0, 50.0)
        );
    }

    #[test]
    fn anchor_point_clamped_flips_and_clamps() {
        let trigger = (100.0, 50.0, 80.0, 20.0);
        let popup = (40.0, 30.0);

        assert_eq!(
            anchor_point_clamped(trigger, popup, Placement::RightOf, (0.0, 0.0, 300.0, 300.0)),
            (180.0, 50.0),
        );
        assert_eq!(
            anchor_point_clamped(trigger, popup, Placement::RightOf, (0.0, 0.0, 200.0, 300.0)),
            (60.0, 50.0),
        );
        let near_left = (10.0, 50.0, 20.0, 20.0);
        let (x, _) = anchor_point_clamped(
            near_left,
            popup,
            Placement::LeftOf,
            (0.0, 0.0, 300.0, 300.0),
        );
        assert!(
            x >= 0.0,
            "the popup is clamped on-screen, not run off the left edge"
        );
    }

    #[test]
    fn anchor_point_below_ignores_popup_size() {
        let trigger = (10.0, 10.0, 30.0, 12.0);
        assert_eq!(
            anchor_point(trigger, (0.0, 0.0), Placement::Below),
            anchor_point(trigger, (999.0, 999.0), Placement::Below),
        );
    }
}
