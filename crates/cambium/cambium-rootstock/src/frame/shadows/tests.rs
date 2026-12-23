use netrender::vello_backends::{CpuSession, SparseResourceLimits};
use paint_list_api::{DeviceIntSize, EngineId, LayoutSize};
use paint_list_render::bundle::{CheckedCapture, PortablePaintCapture};

use super::*;

const WIDTH: usize = 110;
const HEIGHT: usize = 90;

fn page(shadow: ShadowItem) -> PaintEnvelope {
    PaintEnvelope {
        engine: EngineId::GENET,
        viewport: DeviceIntSize::new(WIDTH as i32, HEIGHT as i32),
        generation: 1,
        commands: vec![PaintCmd::DrawShadow(shadow)],
        fonts: Vec::new(),
        images: Vec::new(),
    }
}

fn shadow(clip_mode: BoxShadowClipMode, corner: f32, blur: f32, spread: f32) -> ShadowItem {
    around([60.0, 40.0], clip_mode, corner, blur, spread)
}

fn around(
    [width, height]: [f32; 2],
    clip_mode: BoxShadowClipMode,
    corner: f32,
    blur: f32,
    spread: f32,
) -> ShadowItem {
    let (x, y) = (WIDTH as f32 / 2.0, HEIGHT as f32 / 2.0);
    let bounds = LayoutRect::new(
        LayoutPoint::new(x - width / 2.0, y - height / 2.0),
        LayoutPoint::new(x + width / 2.0, y + height / 2.0),
    );
    let corner = LayoutSize::new(corner, corner);
    ShadowItem {
        placement: CommonPlacement::new(bounds),
        box_bounds: bounds,
        offset: LayoutVector2D::new(3.0, 5.0),
        color: ColorF::new(0.0, 0.0, 0.0, 0.8),
        blur_radius: blur,
        spread_radius: spread,
        border_radius: BorderRadius {
            top_left: corner,
            top_right: corner,
            bottom_right: corner,
            bottom_left: corner,
        },
        clip_mode,
    }
}

fn checked(envelope: PaintEnvelope) -> Result<CheckedCapture, String> {
    CheckedCapture::new(PortablePaintCapture {
        envelope,
        producers: Vec::new(),
    })
    .map_err(|refused| format!("{refused:?}"))
}

/// How opaque each pixel is, from 0 to 1.
fn drawn(shadow: ShadowItem) -> Vec<f32> {
    let translated = checked(as_shapes(page(shadow)))
        .expect("nothing the portable renderer refuses")
        .translate()
        .expect("translated");
    assert!(translated.box_shadow_masks.is_empty());
    let mut session = CpuSession::new(SparseResourceLimits::default());
    let frame = session.render(&translated.scene).expect("drawn");
    frame
        .data_as_u8_slice()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| f32::from(pixel[3]) / 255.0)
        .collect()
}

/// How much of each pixel lies inside a rounded box.
fn covered(outline: Option<Outline>) -> Vec<f32> {
    let Some(outline) = outline else {
        return vec![0.0; WIDTH * HEIGHT];
    };
    let inside = |x: f32, y: f32| {
        if x < outline.left || x > outline.right || y < outline.top || y > outline.bottom {
            return false;
        }
        let [tl, tr, br, bl] = outline.corners;
        let from_left = x - outline.left;
        let from_top = y - outline.top;
        let from_right = outline.right - x;
        let from_bottom = outline.bottom - y;
        [
            (tl, from_left, from_top),
            (tr, from_right, from_top),
            (br, from_right, from_bottom),
            (bl, from_left, from_bottom),
        ]
        .into_iter()
        .all(|([across, down], x, y)| {
            x >= across || y >= down || (1.0 - x / across).powi(2) + (1.0 - y / down).powi(2) <= 1.0
        })
    };
    (0..WIDTH * HEIGHT)
        .map(|index| {
            let (x, y) = ((index % WIDTH) as f32, (index / WIDTH) as f32);
            let hits = (0..25)
                .filter(|part| {
                    let (across, down) = ((part % 5) as f32, (part / 5) as f32);
                    inside(x + (across + 0.5) / 5.0, y + (down + 0.5) / 5.0)
                })
                .count();
            hits as f32 / 25.0
        })
        .collect()
}

/// A Gaussian blur, one axis after the other, as CSS defines it.
fn blurred(picture: Vec<f32>, deviation: f32) -> Vec<f32> {
    if deviation <= 0.0 {
        return picture;
    }
    let reach = (deviation * 4.0).ceil() as isize;
    let weights: Vec<f32> = (-reach..=reach)
        .map(|at| (-(at as f32).powi(2) / (2.0 * deviation * deviation)).exp())
        .collect();
    let whole: f32 = weights.iter().sum();
    let along = |picture: &[f32], across: bool| -> Vec<f32> {
        (0..WIDTH * HEIGHT)
            .map(|index| {
                let (x, y) = ((index % WIDTH) as isize, (index / WIDTH) as isize);
                let sum: f32 = weights
                    .iter()
                    .zip(-reach..=reach)
                    .map(|(weight, by)| {
                        let (x, y) = if across { (x + by, y) } else { (x, y + by) };
                        let here =
                            (0..WIDTH as isize).contains(&x) && (0..HEIGHT as isize).contains(&y);
                        if here {
                            weight * picture[y as usize * WIDTH + x as usize]
                        } else {
                            0.0
                        }
                    })
                    .sum();
                sum / whole
            })
            .collect()
    };
    along(&along(&picture, true), false)
}

/// The shadow as CSS defines it, computed pixel by pixel.
fn defined(shadow: &ShadowItem) -> Vec<f32> {
    let inset = shadow.clip_mode == BoxShadowClipMode::Inset;
    let spread = if inset {
        -shadow.spread_radius
    } else {
        shadow.spread_radius
    };
    let edge = Outline::of(&shadow.box_bounds, &shadow.border_radius);
    let shape = edge
        .resized([spread; 2], |radius| spread_corner(radius, spread))
        .map(|shape| shape.moved(shadow.offset));
    let deviation = shadow.blur_radius * 0.5;
    let shape = blurred(covered(shape), deviation);
    covered(Some(edge))
        .into_iter()
        .zip(shape)
        .map(|(edge, shape)| {
            shadow.color.a
                * if inset {
                    edge * (1.0 - shape)
                } else {
                    (1.0 - edge) * shape
                }
        })
        .collect()
}

#[test]
fn a_list_without_shadows_stays_as_it_is() {
    let mut list = page(shadow(BoxShadowClipMode::Outset, 0.0, 0.0, 0.0));
    list.commands = vec![PaintCmd::PopClip, PaintCmd::PopTransform];
    assert_eq!(as_shapes(list.clone()), list);
}

#[test]
fn a_rounded_shadow_is_refused_unless_it_is_drawn_as_shapes() {
    let rounded = page(shadow(BoxShadowClipMode::Inset, 6.0, 0.0, 2.0));
    let refusal = checked(rounded.clone()).expect_err("still refused");
    assert!(refusal.contains("rounded shadow"), "{refusal}");
    assert!(checked(as_shapes(rounded)).is_ok());
}

/// The largest difference from the definition in any pixel, as a share of the shadow's
/// own opacity.
fn off(shadow: ShadowItem) -> f32 {
    let expected = defined(&shadow);
    let full = shadow.color.a;
    drawn(shadow)
        .iter()
        .zip(&expected)
        .map(|(drawn, defined)| (drawn - defined).abs() / full)
        .fold(0.0, f32::max)
}

#[test]
fn shadows_look_as_css_defines_them() {
    let shapes = [
        ([60.0, 40.0], 0.0),
        ([60.0, 40.0], 6.0),
        ([60.0, 40.0], 20.0),
        ([60.0, 10.0], 0.0),
        ([12.0, 12.0], 6.0),
    ];
    for clip_mode in [BoxShadowClipMode::Outset, BoxShadowClipMode::Inset] {
        for (size, corner) in shapes {
            for (blur, spread) in [(0.0, 3.0), (4.0, 0.0), (16.0, -2.0), (16.0, 4.0)] {
                let off = off(around(size, clip_mode, corner, blur, spread));
                let most = if corner * 2.0 < size[1] { 0.07 } else { 0.12 };
                assert!(
                    off < most,
                    "{off}: {clip_mode:?} {size:?} {corner} {blur} {spread}"
                );
            }
        }
    }
}

#[test]
fn a_spread_that_leaves_nothing_fills_or_vanishes() {
    let full = drawn(shadow(BoxShadowClipMode::Inset, 6.0, 0.0, 60.0));
    assert!((full[HEIGHT / 2 * WIDTH + WIDTH / 2] - 0.8).abs() < 0.01);
    let gone = drawn(shadow(BoxShadowClipMode::Outset, 6.0, 0.0, -60.0));
    assert!(gone.iter().all(|pixel| *pixel == 0.0));
}

#[test]
fn numbers_that_are_none_draw_nothing() {
    let mut odd = shadow(BoxShadowClipMode::Outset, 0.0, 4.0, 0.0);
    odd.offset.x = f32::NAN;
    assert!(as_shapes(page(odd)).commands.is_empty());
}
