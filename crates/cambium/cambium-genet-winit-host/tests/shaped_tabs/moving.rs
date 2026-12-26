//! What changes on the way to another tab, and at the sides of a strip that scrolls.
use super::picture::Picture;
use super::*;
use sprigging::{TabsFade, TabsFadeLeaf};
use tinct::contrast;

const MANY: [&str; 9] = [
    "Notes", "Sources", "History", "Links", "Drafts", "People", "Places", "Dates", "Letters",
];

fn color(page: &Page, at: usize) -> String {
    page.computed_value(find(page, "tab", at), "color").unwrap()
}

fn is_selected(page: &Page, at: usize) -> bool {
    attribute(page, find(page, "tab", at), "aria-selected").as_deref() == Some("true")
}

/// The names change colour on the way, which moves nothing and is the only thing the DOM hears of.
#[test]
fn the_raised_part_slides_and_each_name_changes_colour_as_it_passes() {
    let mut page = Setup::default().open(App::default());
    let (plain, chosen) = (color(&page, 0), color(&page, 1));
    assert_ne!(plain, chosen);
    let (from, to) = (span(&page, 1), span(&page, 3));
    let middle = |[left, right]: [f32; 2]| (left + right) / 2.0;
    assert!(near(shown(&mut page).raised.unwrap(), from));
    page.set_press_clock(1000.0);
    page.update(|app| app.selected = 3);
    page.set_press_clock(1000.0);
    assert!(near(shown(&mut page).raised.unwrap(), from), "not yet");
    assert!(is_selected(&page, 3) && !is_selected(&page, 1), "at once");
    assert_eq!(
        (color(&page, 1), color(&page, 3)),
        (chosen.clone(), plain.clone())
    );

    let places = |page: &Page| [0, 1, 2, 3].map(|at| rect(page, "shaped-tab-label", at));
    let (before, mut last, mut changes) = (places(&page), from[0], 0);
    for step in 1..=24 {
        page.set_press_clock(1000.0 + 10.0 * f64::from(step));
        let work = page.relayout_profile();
        let [left, right] = shown(&mut page).raised.unwrap();
        assert!(left > last || step == 24, "{step}");
        last = left;
        let around = |span| left <= middle(span) && middle(span) <= right;
        for (at, span) in [(1, from), (3, to)] {
            let wanted = if around(span) { &chosen } else { &plain };
            assert_eq!(&color(&page, at), wanted, "{step}: {at}");
        }
        assert_eq!(color(&page, 2), plain, "{step}");
        changes += work.layout_mutations;
        assert_eq!(work.layout_rebuilt, work.layout_mutations > 0, "{step}");
        assert_eq!(places(&page), before, "{step}");
        assert!(
            work.leaf_repaints <= 1,
            "{step}: only the edge is drawn again"
        );
    }
    assert!(near([last, last], [to[0], to[0]]));
    assert_eq!(changes, 2, "one for each of the two names");
}

#[test]
fn a_disabled_tab_keeps_its_own_colour_while_it_is_selected() {
    let open = |selected| {
        Setup::default().open(App {
            disabled: Some(1),
            selected,
            ..App::default()
        })
    };
    let resting = color(&open(0), 1);
    assert_eq!(color(&open(1), 1), resting);
    assert_ne!(color(&open(0), 2), resting);
}

#[test]
fn a_turn_on_the_way_and_no_motion_leave_every_name_right() {
    for motion in [Motion::Full, Motion::None] {
        let setup = Setup {
            motion,
            ..Setup::default()
        };
        let mut page = setup.open(App::default());
        let (plain, chosen) = (color(&page, 0), color(&page, 1));
        for (now, selected) in [(1000.0, 3), (1050.0, 0), (1090.0, 2)] {
            page.set_press_clock(now);
            page.update(|app| app.selected = selected);
            page.set_press_clock(now);
            if motion == Motion::None {
                assert_eq!(color(&page, selected), chosen, "at once");
            }
        }
        page.set_press_clock(1400.0);
        for at in 0..4 {
            let wanted = if at == 2 { &chosen } else { &plain };
            assert_eq!(&color(&page, at), wanted, "{motion:?} {at}");
        }
    }
}

fn fade(page: &mut Page) -> Option<TabsFade> {
    let key = page.with_dom(|dom| {
        let over = dom.all_with_class(dom.document(), "shaped-tabs-fade");
        custom_leaf_key(dom, *over.first()?)
    });
    let leaf = page.leaves().get_mut_as::<TabsFadeLeaf>(&key.unwrap());
    leaf.expect("the host made the leaf").shown().cloned()
}

#[test]
fn a_strip_fades_at_a_side_with_more_tabs_until_it_is_scrolled_there() {
    assert_eq!(fade(&mut Setup::default().open(App::default())), None);
    let open = |direction, width| {
        let setup = Setup {
            width,
            ..Setup::default()
        };
        setup.open(App {
            names: MANY.to_vec(),
            direction,
            ..App::default()
        })
    };
    // The host has no scrolling to the left of where a strip starts, so there the tabs get
    // narrower until none can. This many don't fit then either.
    assert_eq!(fade(&mut open("rtl", 500.0)), None);
    assert_eq!(fade(&mut open("rtl", 220.0)).unwrap().sides, [1.0, 0.0]);
    let mut page = open("ltr", 500.0);
    assert_eq!(fade(&mut page).unwrap().sides, [0.0, 1.0]);
    let [x, y, ..] = rect(&page, "tablist", 0);
    page.wheel_at(x + 20.0, y + 10.0, 60.0, 0.0);
    page.set_press_clock(0.0);
    let sides = fade(&mut page).unwrap().sides;
    assert!(sides[0] > 0.0 && sides[1] == 1.0, "{sides:?}");
    page.wheel_at(x + 20.0, y + 10.0, 4000.0, 0.0);
    page.set_press_clock(0.0);
    assert_eq!(fade(&mut page).unwrap().sides, [1.0, 0.0]);
}

/// A press on a faded name goes to its tab.
#[test]
fn the_fade_takes_no_presses() {
    let mut page = Setup::default().open(App {
        names: MANY.to_vec(),
        ..App::default()
    });
    let [x, y, width, height] = rect(&page, "tablist", 0);
    let edge = x + width - 6.0;
    let at = (0..MANY.len()).find(|at| {
        let [left, _, wide, _] = rect(&page, "tab", *at);
        left < edge && edge < left + wide
    });
    page.click_at(edge, y + height / 2.0);
    assert!(is_selected(&page, at.expect("a tab at the edge")));
}

/// The picture with the fade against one without it, in the first tab and beside it.
#[test]
fn a_fade_covers_names_and_neither_the_raised_part_nor_a_ring() {
    for contour in TabContour::ALL {
        for (selected, disabled) in [(0, None), (1, Some(1)), (4, None)] {
            let what = format!("{contour:?} {selected}");
            let mut page = Setup::of(*contour, 55).open(App {
                names: MANY.to_vec(),
                selected,
                disabled,
                ..App::default()
            });
            if disabled.is_some() {
                page.tab(true);
            }
            let [x, y, ..] = rect(&page, "tablist", 0);
            page.wheel_at(x + 20.0, y + 10.0, 30.0, 0.0);
            page.set_press_clock(0.0);
            let faded = Picture::of(page.capture_portable());
            let paint = shown(&mut page);
            let key = page.with_dom(|dom| {
                custom_leaf_key(
                    dom,
                    dom.all_with_class(dom.document(), "shaped-tabs-fade")[0],
                )
            });
            assert!(fade(&mut page).is_some(), "{what}");
            let [left, top, ..] = rect(&page, "shaped-tabs", 0);
            let leaf = page.leaves().get_mut_as::<TabsFadeLeaf>(&key.unwrap());
            leaf.unwrap().paint_as(None);
            let plain = Picture::of(page.capture_portable());
            let lines = [paint.raised, paint.focus].into_iter().flatten();
            let lines: Vec<_> = lines.flat_map(|span| paint.climb(span)).collect();
            for [x, y] in lines.into_iter().chain(paint.ring().unwrap_or_default()) {
                let at = ((left + x) as usize, (top + y) as usize);
                let (one, other) = (faded.at(at.0, at.1), plain.at(at.0, at.1));
                assert!(contrast(one, other) < 1.05, "{what}: {x} {y}");
            }
        }
    }
}
