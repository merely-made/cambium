//! The focus ring of a tab: one, inside its outline, and clear of what is behind it.
use super::picture::Picture;
use super::*;
use tinct::contrast;

/// How many separate stretches of a row stand out from `ground`, and how many the middle has.
fn stretches(row: impl Iterator<Item = tinct::Srgb>, ground: tinct::Srgb) -> usize {
    let out: Vec<_> = row.map(|color| contrast(color, ground) >= 3.0).collect();
    out.windows(2).filter(|pair| !pair[0] && pair[1]).count()
}

/// Straight down through a tab, beside its label: the outline of a raised one, then the ring's top
/// and its bottom.
#[test]
fn the_ring_stands_out_in_every_theme() {
    let registry = ThemeRegistry::default();
    for theme in registry.list() {
        for mode in [Mode::Light, Mode::Dark, Mode::HcLight, Mode::HcDark] {
            for look in NamedLook::ALL {
                for density in [Density::Compact, Density::Regular] {
                    let mut theme = theme.clone();
                    theme.buttons = look.look();
                    theme.measures.density = density;
                    let what = format!("{} {mode:?} {look:?} {density:?}", theme.id);
                    let mut page = open(&theme, &mode, "bg", 500.0, App::default());
                    let resting = Picture::of(page.capture_portable());
                    page.tab(true);
                    assert!(shown(&mut page).focus.is_some(), "{what}");
                    let picture = Picture::of(page.capture_portable());
                    let [x, y, _, height] = rect(&page, "shaped-tab-label", 1);
                    let [_, strip, _, tall] = rect(&page, "tab", 1);
                    let column = x as usize + 2;
                    let changed = |from: f32, to: f32| {
                        (from as usize..to as usize)
                            .any(|y| contrast(picture.at(column, y), resting.at(column, y)) >= 3.0)
                    };
                    assert!(changed(strip, y + height / 2.0), "above, {what}");
                    assert!(changed(y + height / 2.0, strip + tall), "below, {what}");
                }
            }
        }
    }
}

#[test]
fn a_tab_that_is_not_selected_has_its_ring_on_the_ground_or_its_tint() {
    let registry = ThemeRegistry::default();
    for theme in registry.list() {
        for mode in [Mode::Light, Mode::Dark, Mode::HcLight, Mode::HcDark] {
            for hovered in [false, true] {
                let what = format!("{} {mode:?} {hovered}", theme.id);
                let mut page = open(
                    theme,
                    &mode,
                    "bg",
                    500.0,
                    App {
                        disabled: Some(1),
                        ..App::default()
                    },
                );
                let (x, y) = middle(&page, 0);
                if hovered {
                    page.move_to(x, y);
                }
                page.tab(true);
                assert!(
                    near(shown(&mut page).focus.unwrap(), span(&page, 0)),
                    "{what}"
                );
                let picture = Picture::of(page.capture_portable());
                let [x, y, _, height] = rect(&page, "tab", 0);
                let column = (x + rect(&page, "tab", 0)[2] / 2.0) as usize;
                let ground = picture.at(column, y as usize + 2);
                let rows = y as usize + 2..y as usize + 7;
                let ring = rows.map(|y| picture.at(column, y));
                assert_eq!(stretches(ring, ground), 1, "{what}, {height}");
            }
        }
    }
}

/// Every point of the ring of the tab before the raised one, and of the one after it.
#[test]
fn a_ring_beside_the_raised_tab_is_drawn_all_around() {
    for contour in TabContour::ALL {
        for direction in ["ltr", "rtl"] {
            for density in [Density::Compact, Density::Regular] {
                for (selected, focused) in [(1, 0), (0, 1)] {
                    let what = format!("{contour:?} {direction} {density:?} {focused}");
                    let setup = Setup {
                        density,
                        ..Setup::of(*contour, 55)
                    };
                    let mut page = setup.open(App {
                        disabled: Some(selected),
                        selected,
                        direction,
                        ..App::default()
                    });
                    let resting = Picture::of(page.capture_portable());
                    page.tab(true);
                    let paint = shown(&mut page);
                    assert!(near(paint.focus.unwrap(), span(&page, focused)), "{what}");
                    let [left, top, ..] = rect(&page, "shaped-tabs", 0);
                    let picture = Picture::of(page.capture_portable());
                    for [x, y] in paint.ring().expect("a ring") {
                        let (x, y) = ((left + x) as usize, (top + y) as usize);
                        let ring = contrast(picture.at(x, y), resting.at(x, y));
                        assert!(ring > 1.7, "{what}: {x} {y} {ring}");
                    }
                    let [x, y, width, height] = rect(&page, "shaped-tab-label", focused);
                    for [px, py] in paint.ring().unwrap() {
                        let (px, py) = (px + left, py + top);
                        let is_in =
                            px > x && px < x + width && py > y + 3.0 && py < y + height - 3.0;
                        assert!(!is_in, "{what}: over the name");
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
    let controls = cambium::CONTROLS_CSS;
    for closable in [false, true] {
        let sheet = format!("{tokens}\n{controls}\n{SHAPED_TABS_CSS}\n{catalog}");
        let app = App {
            closable,
            ..App::default()
        };
        let mut page = Page::new(sheet, app, view as fn(&App) -> Child);
        page.layout_at(600.0, 400.0);
        let (x, y) = middle(&page, 1);
        page.click_at(x - 10.0, y);
        page.relayout();
        assert_eq!(shown(&mut page).focus, None, "after a press");
        page.tab(true);
        page.tab(false);
        page.relayout();
        assert!(shown(&mut page).focus.is_some());
        let tab = page.focus().expect("a tab has the focus");
        assert_eq!(attribute(&page, tab, "role").as_deref(), Some("tab"));
        let outline = page.computed_value(tab, "outline-style");
        assert_eq!(outline.as_deref(), Some("none"));
    }
}

/// The page with more of a sheet, which sets the ring that all controls have.
fn with_ring(more: &str) -> Page {
    let app = App {
        closable: true,
        ..App::default()
    };
    with_more(more, app)
}

pub(super) fn with_more(more: &str, app: App) -> Page {
    let setup = Setup::default();
    let sheet = format!(
        "{}\n{SHAPED_TABS_CSS}\nmain {{ padding:20px; width:460px; font:13px sans-serif; \
         background:var(--tabard-color-bg); color:var(--tabard-color-text); }}\n{more}",
        setup
            .theme()
            .css_custom_properties_for_mode(&Mode::Light)
            .unwrap()
    );
    let mut page = Page::new(sheet, app, view as fn(&App) -> Child);
    page.set_press_clock(0.0);
    page.layout_at(500.0, 200.0);
    page
}

#[test]
fn the_ring_has_the_colour_and_the_width_that_all_rings_have() {
    let mut page = with_ring(
        ":root { --cambium-focus-ring-color: #0000ff; --cambium-focus-ring-width: 3px; }",
    );
    page.tab(true);
    let paint = shown(&mut page);
    let color = paint.colors.focus;
    assert_eq!([color.r, color.g, color.b], [0.0, 0.0, 1.0]);
    assert_eq!(paint.focus_width, 3.0);
}

/// Without a ring there is a fault, so the checker does look at the drawn one.
#[test]
fn the_checker_measures_the_drawn_ring() {
    let unmarked = |more| {
        let report = with_ring(more).conformance(&[]);
        let mut found = report.findings.iter();
        found.any(|found| found.rule == Rule::FocusVisible)
    };
    assert!(!unmarked(""));
    assert!(unmarked(":root { --cambium-focus-ring-width: 0px; }"));
}

/// The checker scrolls to the tabs that are out of view, and the raised part goes along.
#[test]
fn names_out_of_view_are_measured_where_the_raised_part_is_then() {
    for selected in [0, 1] {
        let mut page = Setup::default().open(App {
            names: (0..14).map(|_| "Recordings").collect(),
            selected,
            ..App::default()
        });
        let report = page.conformance(&[]);
        let mut found = report.findings.iter();
        assert!(
            !found.any(|found| found.rule == Rule::Contrast),
            "{selected}: {report}"
        );
    }
}

#[test]
fn without_a_theme_the_names_can_be_read_and_a_clear_fill_stays_clear() {
    let open = |more: &str| {
        let sheet = format!("{SHAPED_TABS_CSS}\nmain {{ background:#fff; }}\n{more}");
        let mut page = Page::new(sheet, App::default(), view as fn(&App) -> Child);
        page.layout_at(500.0, 200.0);
        page
    };
    let mut page = open("");
    let report = page.conformance(&[]);
    let mut found = report.findings.iter();
    assert!(!found.any(|found| found.rule == Rule::Contrast), "{report}");
    let mut page = open(":root { --cambium-shaped-tabs-fill: transparent; }");
    assert_eq!(shown(&mut page).colors.fill.a, 0.0);
}
