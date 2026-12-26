use netrender::vello_backends::{CpuSession, SparseResourceLimits};
use paint_list_api::{
    BorderSide, BorderStyle, BoxShadowClipMode, ClipSpec, CommonPlacement, DeviceIntSize, EngineId,
    LayoutPoint, LayoutSideOffsets, LayoutSize, LayoutVector2D, PaintEnvelope, PathCommand,
    PathItem, RectItem, ShadowItem, StrokeCap, StrokeItem, StrokeJoin,
};
use paint_list_render::bundle::{CheckedCapture, PortablePaintCapture};

use super::*;

const SIZE: usize = 100;
const RED: ColorF = ColorF::new(0.8, 0.1, 0.1, 1.0);
const BLUE: ColorF = ColorF::new(0.1, 0.2, 0.9, 1.0);

fn rect(x: f32, y: f32, width: f32, height: f32) -> LayoutRect {
    LayoutRect::new(
        LayoutPoint::new(x, y),
        LayoutPoint::new(x + width, y + height),
    )
}

fn fill(bounds: LayoutRect, color: ColorF) -> PaintCmd {
    PaintCmd::DrawRect(RectItem {
        placement: CommonPlacement::new(bounds),
        color,
    })
}

fn round(by: f32) -> BorderRadius {
    let corner = LayoutSize::new(by, by);
    BorderRadius {
        top_left: corner,
        top_right: corner,
        bottom_left: corner,
        bottom_right: corner,
    }
}

fn clip(kind: ClipKind) -> PaintCmd {
    PaintCmd::PushClip(ClipSpec { kind })
}

fn border(bounds: LayoutRect, width: f32, radius: f32) -> PaintCmd {
    let side = BorderSide {
        color: BLUE,
        style: BorderStyle::Solid,
    };
    PaintCmd::DrawBorder(BorderItem {
        placement: CommonPlacement::new(bounds),
        widths: LayoutSideOffsets::new(width, width, width, width),
        details: BorderDetails::Normal(NormalBorder {
            left: side,
            right: side,
            top: side,
            bottom: side,
            radius: round(radius),
            do_aa: true,
        }),
    })
}

fn see_through(color: ColorF, a: f32) -> ColorF {
    ColorF { a, ..color }
}

fn triangle() -> PathData {
    PathData {
        commands: vec![
            PathCommand::MoveTo(LayoutPoint::new(60.0, 60.0)),
            PathCommand::LineTo(LayoutPoint::new(95.0, 60.0)),
            PathCommand::LineTo(LayoutPoint::new(60.0, 95.0)),
            PathCommand::Close,
        ],
    }
}

/// Everything the canvas knows, one over the other.
fn page() -> Vec<PaintCmd> {
    let layer = LayerSpec {
        opacity: 0.5,
        ..LayerSpec::default()
    };
    vec![
        fill(rect(0.0, 0.0, 100.0, 100.0), ColorF::WHITE),
        fill(rect(5.0, 5.0, 40.0, 40.0), see_through(RED, 0.5)),
        clip(ClipKind::RoundedRect {
            rect: rect(10.0, 10.0, 60.0, 30.0),
            radius: round(15.0),
            clip_out: false,
        }),
        fill(rect(0.0, 0.0, 100.0, 100.0), see_through(BLUE, 0.4)),
        PaintCmd::PopClip,
        border(rect(50.0, 5.0, 40.0, 40.0), 8.0, 12.0),
        // Far too round for its box, as a chip is.
        border(rect(64.0, 14.0, 34.0, 18.0), 4.0, 999.0),
        PaintCmd::PushTransform(TransformSpec {
            origin: LayoutPoint::new(10.0, 50.0),
            transform: LayoutTransform::scale(2.0, 1.5, 1.0),
            kind: Default::default(),
        }),
        PaintCmd::PushLayer(layer),
        fill(rect(0.0, 0.0, 20.0, 20.0), RED),
        fill(rect(5.0, 5.0, 10.0, 10.0), BLUE),
        PaintCmd::PopLayer,
        PaintCmd::PopTransform,
        PaintCmd::DrawPath(PathItem {
            placement: CommonPlacement::new(rect(60.0, 60.0, 35.0, 35.0)),
            path: triangle(),
            fill: Some(see_through(BLUE, 0.7)),
            stroke: None,
        }),
        PaintCmd::DrawStroke(StrokeItem {
            placement: CommonPlacement::new(rect(0.0, 0.0, 100.0, 100.0)),
            path: PathData {
                commands: vec![
                    PathCommand::MoveTo(LayoutPoint::new(5.0, 95.0)),
                    PathCommand::LineTo(LayoutPoint::new(55.0, 88.0)),
                ],
            },
            color: RED,
            width: 6.0,
            cap: StrokeCap::Butt,
            join: StrokeJoin::Miter,
            dash: None,
        }),
    ]
}

fn whole(commands: &[PaintCmd], clear: ColorF) -> (Canvas, Part) {
    let size = SIZE as f32;
    let canvas = Canvas::new(commands, [size; 2], clear);
    let part = canvas.part([0.0, 0.0, size, size]);
    (canvas, part)
}

fn rendered(commands: Vec<PaintCmd>) -> Vec<[u8; 4]> {
    let envelope = PaintEnvelope {
        engine: EngineId::GENET,
        viewport: DeviceIntSize::new(SIZE as i32, SIZE as i32),
        generation: 1,
        commands,
        fonts: Vec::new(),
        images: Vec::new(),
    };
    let capture = CheckedCapture::new(PortablePaintCapture {
        envelope,
        producers: Vec::new(),
    });
    let translated = capture.expect("allowed").translate().expect("translated");
    let mut session = CpuSession::new(SparseResourceLimits::default());
    let frame = session.render(&translated.scene).expect("drawn");
    frame.data_as_u8_slice().as_chunks::<4>().0.to_vec()
}

#[test]
fn the_canvas_and_the_renderer_agree() {
    let page = page();
    let (canvas, part) = whole(&page, ColorF::BLACK);
    let end = page.len();
    let pixels = rendered(page);
    let at = |x: f32, y: f32| {
        let color = canvas.before(&part, end, [x, y]).expect("known");
        [color.r, color.g, color.b].map(|part| part * 255.0)
    };
    let mut compared = 0;
    for (index, pixel) in pixels.iter().enumerate() {
        let (x, y) = ((index % SIZE) as f32 + 0.5, (index / SIZE) as f32 + 0.5);
        if !(2.0..98.0).contains(&x) || !(2.0..98.0).contains(&y) {
            continue;
        }
        let here = at(x, y);
        // The renderer softens edges, so they don't count.
        let beside = |step: i32| (step % 5 - 2) as f32 / 2.0;
        if (0..25).any(|step| at(x + beside(step), y + beside(step / 5)) != here) {
            continue;
        }
        compared += 1;
        for (known, drawn) in here.iter().zip(pixel) {
            let apart = (known - f32::from(*drawn)).abs();
            assert!(apart <= 3.0, "at {x}, {y}: {here:?} and {pixel:?}");
        }
    }
    assert!(compared > 6_000, "only {compared} pixels compared");
}

fn shadow(blur: f32, clip_mode: BoxShadowClipMode) -> PaintCmd {
    let bounds = rect(25.0, 25.0, 50.0, 50.0);
    PaintCmd::DrawShadow(ShadowItem {
        placement: CommonPlacement::new(bounds),
        box_bounds: bounds,
        offset: LayoutVector2D::new(2.0, 4.0),
        color: see_through(BLUE, 0.6),
        blur_radius: blur,
        spread_radius: 3.0,
        border_radius: round(8.0),
        clip_mode,
    })
}

/// The renderer's blur is an approximation, and so is this one.
#[test]
fn a_shadow_is_as_dark_as_the_renderer_draws_it() {
    let ground = || fill(rect(0.0, 0.0, 100.0, 100.0), ColorF::WHITE);
    for clip_mode in [BoxShadowClipMode::Outset, BoxShadowClipMode::Inset] {
        for blur in [0.0, 6.0, 16.0] {
            let page = vec![ground(), shadow(blur, clip_mode)];
            let (canvas, part) = whole(&page, ColorF::BLACK);
            let pixels = rendered(page);
            let apart = pixels.iter().enumerate().map(|(index, pixel)| {
                let at = [index % SIZE, index / SIZE].map(|at| at as f32 + 0.5);
                let known = canvas.before(&part, 2, at).expect("known");
                (known.r - f32::from(pixel[0]) / 255.0).abs()
            });
            let apart: Vec<f32> = apart.collect();
            let far = apart.iter().filter(|apart| **apart > 0.15).count();
            let mean = apart.iter().sum::<f32>() / apart.len() as f32;
            let case = format!("{clip_mode:?} {blur}: {far} pixels are far off, all by {mean}");
            assert!(far < 60 && mean < 0.02, "{case}");
        }
    }
}

#[test]
fn what_the_commands_do_not_tell_stays_open() {
    let picture = PaintCmd::DrawBackdropBlur(paint_list_api::BackdropBlurSpec {
        bounds: rect(20.0, 20.0, 60.0, 60.0),
        radius_px: 4.0,
    });
    let page = [
        fill(rect(0.0, 0.0, 100.0, 100.0), ColorF::WHITE),
        picture,
        fill(rect(40.0, 40.0, 10.0, 10.0), see_through(RED, 0.5)),
        fill(rect(60.0, 60.0, 10.0, 10.0), RED),
    ];
    let (canvas, part) = whole(&page, ColorF::BLACK);
    let known = |at| canvas.before(&part, page.len(), at).is_some();
    assert!(known([10.0, 10.0]));
    assert!(!known([30.0, 30.0]));
    assert!(!known([45.0, 45.0]));
    // Something opaque settles it again.
    assert!(known([65.0, 65.0]));

    let (canvas, part) = whole(&page[..1], ColorF::TRANSPARENT);
    assert!(canvas.before(&part, 1, [10.0, 10.0]).is_some());
    assert!(canvas.before(&part, 0, [10.0, 10.0]).is_none());
}

#[test]
fn a_hole_and_a_clip_hide_what_lies_there() {
    let hole = ClipKind::RoundedRect {
        rect: rect(20.0, 20.0, 60.0, 60.0),
        radius: round(0.0),
        clip_out: true,
    };
    let page = [
        clip(ClipKind::Rect(rect(0.0, 0.0, 90.0, 100.0))),
        clip(hole),
        fill(rect(0.0, 0.0, 100.0, 100.0), RED),
    ];
    let (canvas, part) = whole(&page, ColorF::BLACK);
    let is_red = |at| canvas.before(&part, page.len(), at) == Some(RED);
    assert!(is_red([10.0, 50.0]));
    assert!(!is_red([50.0, 50.0]));
    assert!(!is_red([95.0, 50.0]));
    assert_eq!(canvas.shown(2, [10.0, 50.0]), Some([10.0, 50.0]));
    assert_eq!(canvas.shown(2, [50.0, 50.0]), None);
}

#[test]
fn ink_in_a_faint_layer_is_faint() {
    let page = [
        fill(rect(0.0, 0.0, 100.0, 100.0), ColorF::WHITE),
        PaintCmd::PushLayer(LayerSpec {
            opacity: 0.5,
            ..LayerSpec::default()
        }),
        fill(rect(0.0, 0.0, 1.0, 1.0), RED),
    ];
    let (canvas, part) = whole(&page, ColorF::BLACK);
    let [below, ink] = canvas
        .with_ink(&part, 2, [50.0, 50.0], ColorF::BLACK)
        .expect("known");
    assert_eq!(below, ColorF::WHITE);
    assert_eq!([ink.r, ink.g, ink.b, ink.a], [0.5, 0.5, 0.5, 1.0]);
}
