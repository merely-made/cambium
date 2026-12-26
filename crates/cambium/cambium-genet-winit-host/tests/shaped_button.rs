//! A button with a drawn shape, in a real window without a screen.
use std::cell::RefCell;

use cambium::{
    ButtonKind, GenetCtx, GenetElement, SHAPED_BUTTON_CSS, custom_leaf_key, el, shaped_button,
};
use cambium_genet_winit_host::Harness;
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::LayoutDom;
use sprigging::{ButtonPaint, ButtonShapeLeaf, SINK_DEPTH};
use tabard::theme::registry::{Mode, THEME_ID_MERELY, ThemeRegistry};
use tabard::{ButtonLook, Contour, Density, Edge, Motion, NamedLook, Press};
use tinct::contrast;

#[derive(Default)]
struct App {
    presses: RefCell<Vec<&'static str>>,
    selected: bool,
    disabled: bool,
}

type Child = Box<dyn cambium::AnyView<App, (), GenetCtx, GenetElement>>;
type Page = Harness<App, fn(&App) -> Child, Child>;

const KINDS: [(ButtonKind, &str); 3] = [
    (ButtonKind::Ordinary, "Cancel"),
    (ButtonKind::Primary, "Save"),
    (ButtonKind::Toolbar, "Notes"),
];

fn page(app: &App) -> Child {
    let button = |(kind, name): (ButtonKind, &'static str)| -> Child {
        let button = shaped_button(kind, name, move |app: &mut App, _| {
            app.presses.borrow_mut().push(name);
        });
        let button = button.disabled(app.disabled);
        Box::new(if app.selected {
            button.pressed(true)
        } else {
            button
        })
    };
    let row = el("div", KINDS.map(button).into_iter().collect::<Vec<_>>());
    let main = el("main", row.attr("class", "row")).attr("lang", "en");
    Box::new(main.attr("class", "component-catalog"))
}

struct Setup {
    look: ButtonLook,
    mode: Mode,
    density: Density,
    motion: Motion,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            look: ButtonLook::default(),
            mode: Mode::Light,
            density: Density::Regular,
            motion: Motion::Full,
        }
    }
}

impl Setup {
    fn theme(&self) -> tabard::Theme {
        let registry = ThemeRegistry::default();
        let mut theme = registry.theme_def(THEME_ID_MERELY).unwrap().clone();
        theme.buttons = self.look;
        theme.measures.density = self.density;
        theme.measures.motion = self.motion;
        theme
    }

    fn open(&self) -> Page {
        open(&self.theme(), &self.mode, "surface")
    }
}

fn open(theme: &tabard::Theme, mode: &Mode, ground: &str) -> Page {
    let sheet = format!(
        "{}\n{SHAPED_BUTTON_CSS}\n\
         main {{ width:500px; height:200px; background:var(--tabard-color-{ground}); \
         color:var(--tabard-color-text); font:13px sans-serif; }}\n\
         .row {{ display:flex; gap:24px; padding:40px; }}",
        theme.css_custom_properties_for_mode(mode).unwrap()
    );
    let mut page = Page::new(sheet, App::default(), page as fn(&App) -> Child);
    page.set_press_clock(0.0);
    page.layout_at(500.0, 200.0);
    page
}

fn find(dom: &ScriptedDom, class: &str, at: usize) -> NodeId {
    dom.all_with_class(dom.document(), class)[at]
}

fn button(page: &Page, at: usize) -> NodeId {
    page.with_dom(|dom| find(dom, "shaped-button", at))
}

fn rect(page: &Page, at: usize) -> (f32, f32, f32, f32) {
    page.painted_rect(button(page, at)).unwrap()
}

fn middle(page: &Page, at: usize) -> (f32, f32) {
    let (x, y, width, height) = rect(page, at);
    (x + width / 2.0, y + height / 2.0)
}

fn shown(page: &mut Page, at: usize) -> ButtonPaint {
    let key =
        page.with_dom(|dom| custom_leaf_key(dom, find(dom, "shaped-button-shape", at)).unwrap());
    let leaf = page.leaves().get_mut_as::<ButtonShapeLeaf>(&key);
    *leaf.expect("the host made the leaf").shown()
}

#[test]
fn every_name_a_theme_publishes_is_one_the_shape_knows() {
    fn known<T>(names: impl Iterator<Item = &'static str>, parse: fn(&str) -> Option<T>) {
        for name in names {
            assert!(parse(name).is_some(), "{name}");
        }
    }
    known(
        tabard::Contour::ALL.iter().map(|step| step.key()),
        sprigging::Contour::from_name,
    );
    known(
        tabard::Edge::ALL.iter().map(|step| step.key()),
        sprigging::ButtonEdge::from_name,
    );
    known(
        tabard::Fill::ALL.iter().map(|step| step.key()),
        sprigging::ButtonFill::from_name,
    );
    known(
        tabard::Press::ALL.iter().map(|step| step.key()),
        sprigging::ButtonPress::from_name,
    );
}

#[test]
fn a_theme_sets_the_look_and_without_one_it_is_facets() {
    let mut mixed = Setup {
        look: NamedLook::Mixed.look(),
        ..Setup::default()
    }
    .open();
    let primary = shown(&mut mixed, 1);
    assert_eq!(primary.contour, sprigging::Contour::Ticket);
    assert_eq!(primary.press, sprigging::ButtonPress::Sink);
    let least = Contour::Ticket.least_strength().part();
    assert!(
        (primary.strength - least).abs() < 0.001,
        "{}",
        primary.strength
    );
    assert!((shown(&mut mixed, 0).strength - 0.35).abs() < 0.001);

    let mut facets = Setup::default().open();
    let mut bare = Page::new(SHAPED_BUTTON_CSS, App::default(), page as fn(&App) -> Child);
    bare.layout_at(500.0, 200.0);
    for at in 0..3 {
        let (themed, bare) = (shown(&mut facets, at), shown(&mut bare, at));
        assert_eq!(
            (
                themed.contour,
                themed.edge,
                themed.fill,
                themed.press,
                themed.strength
            ),
            (
                bare.contour,
                bare.edge,
                bare.fill,
                bare.press,
                bare.strength
            )
        );
    }
}

#[test]
fn height_and_padding_follow_density_and_the_contour() {
    let sizes = Density::ALL.map(|density| {
        let page = Setup {
            density,
            ..Setup::default()
        }
        .open();
        let (_, _, width, height) = rect(&page, 0);
        (width, height)
    });
    assert_eq!(sizes.map(|(_, height)| height), [24.0, 28.0, 34.0]);
    assert!(
        sizes[0].0 < sizes[1].0 && sizes[1].0 < sizes[2].0,
        "{sizes:?}"
    );

    for &edge in Edge::ALL {
        let mut look = NamedLook::Facets.look();
        look.ordinary.edge = edge;
        let page = Setup {
            look,
            density: Density::Compact,
            ..Setup::default()
        }
        .open();
        assert_eq!(rect(&page, 0).3, 24.0, "{edge:?}");
    }

    let mut look = NamedLook::Facets.look();
    look.ordinary.contour = Contour::Arch;
    let arch = Setup {
        look,
        ..Setup::default()
    }
    .open();
    assert!(
        rect(&arch, 0).2 > sizes[1].0 + 6.0,
        "an arch needs more room at its ends"
    );
}

#[test]
fn the_whole_rectangle_can_be_pressed_and_nothing_around_it() {
    for look in NamedLook::ALL {
        let mut page = Setup {
            look: look.look(),
            ..Setup::default()
        }
        .open();
        for (at, (_, name)) in KINDS.into_iter().enumerate() {
            let (x, y, width, height) = rect(&page, at);
            let (right, bottom) = (x + width - 0.5, y + height - 0.5);
            for (x, y) in [
                (x + 0.5, y + 0.5),
                (right, y + 0.5),
                (x + 0.5, bottom),
                (right, bottom),
            ] {
                page.click_at(x, y);
                assert_eq!(
                    page.state().presses.borrow_mut().pop(),
                    Some(name),
                    "{x}, {y}"
                );
            }
            for (x, y) in [
                (x - 2.0, y + 4.0),
                (right + 2.5, y + 4.0),
                (x + 4.0, y - 2.0),
            ] {
                page.click_at(x, y);
                assert_eq!(page.state().presses.borrow_mut().pop(), None, "{x}, {y}");
            }
        }
    }
}

#[test]
fn a_press_moves_with_the_themes_motion() {
    for (motion, halfway, moves) in [
        (Motion::Full, 0.2..0.95, true),
        (Motion::Reduced, 1.0..1.01, true),
        (Motion::None, 1.0..1.01, false),
    ] {
        let mut page = Setup {
            motion,
            ..Setup::default()
        }
        .open();
        let (x, y) = middle(&page, 0);
        page.press_at(x, y);
        page.set_press_clock(0.0);
        page.set_press_clock(40.0);
        let state = shown(&mut page, 0).state;
        assert!(
            halfway.contains(&state.press),
            "{motion:?}: {}",
            state.press
        );
        assert_eq!(state.still, !moves, "{motion:?}");
        page.set_press_clock(400.0);
        assert_eq!(shown(&mut page, 0).state.press, 1.0);
        page.release_at(x, y);
        page.set_press_clock(400.0);
        page.set_press_clock(800.0);
        assert_eq!(shown(&mut page, 0).state.press, 0.0);
    }
}

#[test]
fn a_press_lays_nothing_out_and_sinking_takes_the_label_along() {
    let mut look = NamedLook::Mixed.look();
    for press in [Press::Sink, Press::Contract, Press::Flood] {
        look.primary.press = press;
        let mut page = Setup {
            look,
            ..Setup::default()
        }
        .open();
        page.click_at(490.0, 190.0);
        page.set_press_clock(1000.0);
        let label = page.with_dom(|dom| find(dom, "shaped-button-label", 1));
        let resting = glyphs(&mut page);
        let place = page.painted_rect(label);
        let (x, y) = middle(&page, 1);
        page.move_to(x, y);
        page.relayout();
        page.press_at(x, y);
        // The press moves the focus. What follows is the press alone.
        page.set_press_clock(1000.0);
        for now in [1030.0, 1060.0, 1120.0] {
            page.set_press_clock(now);
            let work = page.relayout_profile();
            assert!(!work.layout_rebuilt, "{press:?} at {now}: {work:?}");
            assert_eq!(work.layout_mutations, 0, "{press:?} at {now}");
            assert_eq!(
                work.leaf_repaints, 1,
                "{press:?} at {now}: only the shape is painted"
            );
        }
        assert_eq!(
            page.painted_rect(label),
            place,
            "it is laid out where it was"
        );
        let held = glyphs(&mut page);
        let down = if press == Press::Sink {
            SINK_DEPTH
        } else {
            0.0
        };
        assert_eq!(held.len(), resting.len());
        for (at, (held, resting)) in held.iter().zip(&resting).enumerate() {
            let expected = if at == 1 { down } else { 0.0 };
            assert!(
                (held.1 - resting.1 - expected).abs() < 0.01,
                "{press:?}: label {at}"
            );
            assert!((held.0 - resting.0).abs() < 0.01);
        }
        page.release_at(x, y);
        page.set_press_clock(1200.0);
        page.set_press_clock(2000.0);
        assert_eq!(glyphs(&mut page), resting, "{press:?}: back in place");
    }
}

/// Where each run of text is painted, with the transforms around it.
fn glyphs(page: &mut Page) -> Vec<(f32, f32)> {
    use paint_list_api::PaintCmd;
    let capture = page.capture_portable().expect("captured").envelope;
    let (mut at, mut stack, mut found) = ((0.0, 0.0), Vec::new(), Vec::new());
    for command in &capture.commands {
        match command {
            PaintCmd::PushTransform(spec) => {
                stack.push(at);
                at = (
                    at.0 + spec.origin.x + spec.transform.m41,
                    at.1 + spec.origin.y + spec.transform.m42,
                );
            },
            PaintCmd::PopTransform => at = stack.pop().expect("balanced"),
            PaintCmd::DrawText(text) => {
                let first = text.glyphs[0].point;
                found.push((at.0 + first.x, at.1 + first.y));
            },
            _ => {},
        }
    }
    assert!(stack.is_empty(), "every transform is closed");
    found
}

#[test]
fn states_come_from_the_button() {
    let mut page = Setup::default().open();
    let (x, y) = middle(&page, 0);
    page.move_to(x, y);
    page.relayout();
    assert!(shown(&mut page, 0).state.hovered);
    assert!(!shown(&mut page, 1).state.hovered);
    page.tab(true);
    assert!(shown(&mut page, 0).state.shows_focus);

    let weight = |page: &Page| page.computed_value(button(page, 0), "font-weight");
    let (before, size) = (weight(&page), rect(&page, 0));
    page.update(|app| app.selected = true);
    assert!(shown(&mut page, 0).state.selected);
    assert_eq!(
        (weight(&page), rect(&page, 0)),
        (before, size),
        "the word stays as it is"
    );

    page.update(|app| app.disabled = true);
    let disabled = shown(&mut page, 1);
    assert!(disabled.state.disabled);
    let (x, y) = middle(&page, 1);
    page.press_at(x, y);
    page.set_press_clock(500.0);
    assert_eq!(shown(&mut page, 1).state.press, 0.0);
    assert!(page.state().presses.borrow().is_empty());
}

#[test]
fn a_button_that_goes_takes_its_leaf_along() {
    fn some(app: &App) -> Child {
        match app.selected {
            true => Box::new(el("main", ())),
            false => page(app),
        }
    }
    let mut page = Page::new(SHAPED_BUTTON_CSS, App::default(), some as fn(&App) -> Child);
    page.layout_at(500.0, 200.0);
    assert_eq!(page.leaves().descriptions().len(), 3);
    page.update(|app| app.selected = true);
    assert!(page.leaves().descriptions().is_empty());
}

#[test]
fn both_looks_conform_in_light_and_dark() {
    for look in NamedLook::ALL {
        for mode in [Mode::Light, Mode::Dark] {
            for density in [Density::Compact, Density::Regular] {
                for selected in [false, true] {
                    let setup = Setup {
                        look: look.look(),
                        mode: mode.clone(),
                        density,
                        ..Setup::default()
                    };
                    let mut page = setup.open();
                    page.update(|app| app.selected = selected);
                    for focus in 0..=KINDS.len() {
                        if focus > 0 {
                            page.tab(true);
                        }
                        let report = page.conformance(&[]);
                        assert!(
                            report.findings.is_empty(),
                            "{look:?} {mode:?} {selected} {focus}: {report}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_label_keeps_its_contrast_on_every_ground_it_can_have() {
    for look in NamedLook::ALL {
        for mode in [Mode::Light, Mode::Dark] {
            let theme = Setup {
                look: look.look(),
                ..Setup::default()
            }
            .theme();
            let derived = theme.palette_for_mode(&mode).unwrap();
            let (palette, accent) = (derived.palette, derived.gated_roles().accent);
            for ground in [palette.surface, palette.surface_2] {
                let ratio = contrast(accent, ground);
                assert!(ratio >= 4.5, "{mode:?}: {ratio}");
            }
            assert!(contrast(palette.on_primary, palette.primary) >= 4.5);
        }
    }
}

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
    let catalog = include_str!("../../cambium/examples/component_catalog.css");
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

/// What shows as pressed is what letting go would click.
#[test]
fn a_button_comes_out_when_the_pointer_leaves_it() {
    let mut page = Setup::default().open();
    let (x, y) = middle(&page, 0);
    page.press_at(x, y);
    page.set_press_clock(0.0);
    page.set_press_clock(500.0);
    assert_eq!(shown(&mut page, 0).state.press, 1.0);
    assert!(page.state().presses.borrow().is_empty(), "not yet");

    page.move_to(490.0, 190.0);
    page.set_press_clock(600.0);
    page.set_press_clock(1500.0);
    assert_eq!(shown(&mut page, 0).state.press, 0.0);
    page.move_to(x, y);
    page.set_press_clock(1600.0);
    page.set_press_clock(2500.0);
    assert_eq!(shown(&mut page, 0).state.press, 1.0, "it is still held");

    page.move_to(490.0, 190.0);
    page.release_at(490.0, 190.0);
    assert!(page.state().presses.borrow().is_empty());
    page.press_at(x, y);
    page.release_at(x, y);
    assert_eq!(*page.state().presses.borrow(), ["Cancel"]);
}

#[test]
fn a_press_does_not_move_for_a_system_that_asks_for_less_motion() {
    use cambium_genet_winit_host::{Motion as SystemMotion, Preferences};
    for (motion, at_once) in [(SystemMotion::Full, false), (SystemMotion::Reduced, true)] {
        let mut page = Setup::default().open();
        page.set_system_preferences(Preferences {
            motion,
            ..Preferences::default()
        });
        page.relayout();
        let (x, y) = middle(&page, 0);
        page.press_at(x, y);
        page.set_press_clock(0.0);
        page.set_press_clock(20.0);
        assert_eq!(
            shown(&mut page, 0).state.press == 1.0,
            at_once,
            "{motion:?}"
        );
    }
}
