use paint_list_api::{
    ClipSpec, ColorF, CommonPlacement, DeviceIntSize, EngineId, FilterOp, FontInstanceKey,
    GlyphInstance, IdNamespace, LayerSpec, LayoutTransform, LayoutVector2D, ShadowSpec,
    TextOptions, TextRunItem,
};

use super::*;

const LINE: f32 = 20.0;

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> LayoutRect {
    LayoutRect::new(LayoutPoint::new(x0, y0), LayoutPoint::new(x1, y1))
}

/// One letter a line, numbered from the top.
fn text(lines: u32) -> PaintCmd {
    PaintCmd::DrawText(TextRunItem {
        placement: CommonPlacement::new(rect(0.0, 0.0, 10.0, lines as f32 * LINE)),
        font_instance: FontInstanceKey(IdNamespace(0), 1),
        font_size: 10.0,
        color: ColorF::BLACK,
        glyphs: (0..lines)
            .map(|index| GlyphInstance {
                index,
                point: LayoutPoint::new(5.0, index as f32 * LINE),
            })
            .collect(),
        options: TextOptions::default(),
    })
}

fn clip(rect: LayoutRect) -> PaintCmd {
    PaintCmd::PushClip(ClipSpec {
        kind: ClipKind::Rect(rect),
    })
}

fn transform(origin: LayoutPoint, transform: LayoutTransform) -> PaintCmd {
    PaintCmd::PushTransform(TransformSpec {
        origin,
        transform,
        kind: TransformKind::Standard,
    })
}

fn quarter_turn() -> LayoutTransform {
    LayoutTransform {
        m11: 0.0,
        m12: 1.0,
        m21: -1.0,
        m22: 0.0,
        ..LayoutTransform::identity()
    }
}

/// The letters each run keeps in a window of 100 by 100.
fn kept(commands: Vec<PaintCmd>) -> Vec<Vec<u32>> {
    let mut page = PaintEnvelope {
        engine: EngineId::GENET,
        viewport: DeviceIntSize::new(100, 100),
        generation: 1,
        commands,
        fonts: Vec::new(),
        images: Vec::new(),
    };
    drop_letters(&mut page);
    page.commands
        .iter()
        .filter_map(|command| match command {
            PaintCmd::DrawText(run) => Some(run.glyphs.iter().map(|glyph| glyph.index).collect()),
            _ => None,
        })
        .collect()
}

fn lines(range: std::ops::RangeInclusive<u32>) -> Vec<Vec<u32>> {
    vec![range.collect()]
}

#[test]
fn a_long_page_keeps_the_letters_near_the_window() {
    assert_eq!(kept(vec![text(50_000)]), lines(0..=7));
}

#[test]
fn a_run_wholly_out_of_view_goes_and_the_next_stays() {
    let commands = vec![
        clip(rect(0.0, -900.0, 100.0, -800.0)),
        text(50),
        PaintCmd::PopClip,
        text(3),
    ];
    assert_eq!(kept(commands), lines(0..=2));
}

#[test]
fn a_scrolled_pane_keeps_the_part_scrolled_to() {
    let scrolled = LayoutTransform::translation(0.0, -1000.0, 0.0);
    let commands = vec![
        clip(rect(0.0, 0.0, 100.0, 100.0)),
        transform(LayoutPoint::zero(), scrolled),
        text(500),
        PaintCmd::PopTransform,
        PaintCmd::PopClip,
    ];
    assert_eq!(kept(commands), lines(48..=57));
}

#[test]
fn scale_and_origin_place_letters_as_the_renderer_does() {
    let doubled = LayoutTransform::scale(2.0, 2.0, 1.0);
    let commands = vec![
        transform(LayoutPoint::new(0.0, -400.0), doubled),
        text(500),
        PaintCmd::PopTransform,
    ];
    assert_eq!(kept(commands), lines(8..=14));
}

#[test]
fn what_cannot_be_placed_is_left_whole() {
    let turned = quarter_turn();
    let filtered = LayerSpec {
        filters: vec![FilterOp::Blur(4.0)],
        ..LayerSpec::default()
    };
    let shadow = ShadowSpec {
        offset: LayoutVector2D::new(0.0, -900.0),
        color: ColorF::BLACK,
        blur_radius: 0.0,
    };
    for push in [
        transform(LayoutPoint::zero(), turned),
        PaintCmd::PushLayer(filtered),
        PaintCmd::PushShadow(shadow),
    ] {
        assert_eq!(kept(vec![push, text(100)]), lines(0..=99));
    }
}

#[test]
fn a_clip_inside_a_turned_part_still_counts() {
    let turned = quarter_turn();
    let commands = vec![
        transform(LayoutPoint::zero(), turned),
        clip(rect(0.0, 0.0, 100.0, 100.0)),
        text(100),
    ];
    assert_eq!(kept(commands), lines(0..=7));
}
