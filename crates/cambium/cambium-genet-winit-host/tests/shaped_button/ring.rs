//! The focus ring: drawn once, all around, and clear of whatever is behind it.
use super::*;

struct Picture {
    width: usize,
    bytes: Vec<u8>,
}

impl Picture {
    fn of(page: &mut Page) -> Self {
        use netrender::vello_backends::{CpuSession, SparseResourceLimits};
        let capture = page.capture_portable().expect("captured");
        let checked = paint_list_render::bundle::CheckedCapture::new(capture).expect("checked");
        let scene = checked.translate().expect("translated").scene;
        let mut session = CpuSession::new(SparseResourceLimits::default());
        let frame = session.render(&scene).expect("drawn");
        Self {
            width: scene.viewport_width as usize,
            bytes: frame.data_as_u8_slice().to_vec(),
        }
    }

    fn at(&self, x: usize, y: usize) -> tinct::Srgb {
        let start = (y * self.width + x) * 4;
        tinct::Srgb::rgb(
            self.bytes[start],
            self.bytes[start + 1],
            self.bytes[start + 2],
        )
    }
}

/// The conformance checker leaves this open for every control, so it is measured here.
#[test]
fn the_focus_ring_goes_all_around_and_stands_out() {
    for look in NamedLook::ALL {
        for mode in [Mode::Light, Mode::Dark] {
            let mut page = Setup {
                look: look.look(),
                mode: mode.clone(),
                ..Setup::default()
            }
            .open();
            let resting = Picture::of(&mut page);
            for at in 0..KINDS.len() {
                page.tab(true);
                let picture = Picture::of(&mut page);
                let (x, y, width, height) = rect(&page, at);
                // From well outside the button, along lines towards its middle.
                let (left, top) = (x as usize - 7, y as usize - 7);
                let (right, bottom) = ((x + width) as usize + 7, (y + height) as usize + 7);
                let ring = |mut line: Box<dyn Iterator<Item = (usize, usize)>>| {
                    line.any(|(x, y)| contrast(picture.at(x, y), resting.at(x, y)) >= 3.0)
                };
                for part in [0.3, 0.5, 0.7] {
                    let across = (x + width * part) as usize;
                    let down = (y + height * part) as usize;
                    let what = format!("{look:?} {mode:?} button {at} at {part}");
                    assert!(
                        ring(Box::new(
                            (left..right / 2 + left / 2).map(move |x| (x, down))
                        )),
                        "left, {what}"
                    );
                    assert!(
                        ring(Box::new(
                            (right / 2 + left / 2..right).map(move |x| (x, down))
                        )),
                        "right, {what}"
                    );
                    assert!(
                        ring(Box::new(
                            (top..top / 2 + bottom / 2).map(move |y| (across, y))
                        )),
                        "top, {what}"
                    );
                    assert!(
                        ring(Box::new(
                            (top / 2 + bottom / 2..bottom).map(move |y| (across, y))
                        )),
                        "bottom, {what}"
                    );
                }
            }
        }
    }
}

/// Whatever the button stands on, in every theme. A gap in that colour parts the ring and the edge.
#[test]
fn the_focus_ring_stands_out_in_every_theme_on_every_ground() {
    let registry = ThemeRegistry::default();
    for theme in registry.list() {
        for mode in [Mode::Light, Mode::Dark, Mode::HcLight, Mode::HcDark] {
            for ground in ["bg", "surface", "surface-2", "surface-hover"] {
                for (look, density) in [
                    (NamedLook::Facets, Density::Compact),
                    (NamedLook::Facets, Density::Regular),
                    (NamedLook::Braces, Density::Compact),
                    (NamedLook::Mixed, Density::Compact),
                    (NamedLook::Braces, Density::Regular),
                ] {
                    let mut theme = theme.clone();
                    theme.buttons = look.look();
                    theme.measures.density = density;
                    let what = format!("{} {mode:?} on {ground}, {look:?} {density:?}", theme.id);
                    let mut page = open(&theme, &mode, ground);
                    for at in 0..KINDS.len() {
                        page.tab(true);
                        let picture = Picture::of(&mut page);
                        let (x, y, width, _) = rect(&page, at);
                        let column = (x + width / 2.0) as usize;
                        let up: Vec<_> = (0..12)
                            .map(|up| picture.at(column, y as usize + 4 - up))
                            .collect();
                        let ground = picture.at(2, 2);
                        // From the outside: ground, the ring, ground again, and then the button.
                        let ring = up.iter().rposition(|color| contrast(*color, ground) >= 3.0);
                        let ring = ring.unwrap_or_else(|| panic!("no ring, {what}, button {at}"));
                        assert_eq!(up[11], ground, "{what}, button {at}");
                        assert!(up[..ring].contains(&ground), "no gap, {what}, button {at}");
                    }
                }
            }
        }
    }
}

/// The drawn ring is the only one, also in a sheet that gives everything an outline.
#[test]
fn a_key_shows_one_ring_and_a_press_shows_none() {
    let theme = Setup::default().theme();
    let tokens = theme.css_custom_properties_for_mode(&Mode::Light).unwrap();
    let catalog = include_str!("../../../cambium/examples/component_catalog.css");
    for sheet in [
        SHAPED_BUTTON_CSS.to_owned(),
        format!("{tokens}\n{SHAPED_BUTTON_CSS}"),
        format!("{tokens}\n{SHAPED_BUTTON_CSS}\n{catalog}"),
    ] {
        let mut page = Page::new(sheet, App::default(), page as fn(&App) -> Child);
        page.layout_at(500.0, 400.0);
        let outline = |page: &Page, at| page.computed_value(button(page, at), "outline-style");
        let (x, y) = middle(&page, 1);
        page.click_at(x, y);
        page.relayout();
        assert_eq!(outline(&page, 1).as_deref(), Some("none"));
        for at in 0..KINDS.len() {
            assert!(!shown(&mut page, at).state.shows_focus, "after a press");
        }
        page.tab(true);
        page.relayout();
        for at in 0..KINDS.len() {
            assert_eq!(shown(&mut page, at).state.shows_focus, at == 2);
            assert_eq!(outline(&page, at).as_deref(), Some("none"));
        }
    }
}
