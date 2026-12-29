//! Where the raised part is: near the corners, among many tabs, scrolled and from right to left.
use super::*;

const MANY: [&str; 14] = [
    "Notes",
    "Sources",
    "History",
    "Links",
    "Drafts",
    "People",
    "Places",
    "Dates",
    "Letters",
    "Maps",
    "Recordings",
    "Photographs",
    "Bills",
    "Bin",
];
const LONG: [&str; 4] = [
    "Notes on the long way round",
    "Sources that were hard to find",
    "History of the whole undertaking",
    "Links to everything else there is",
];

fn setups() -> impl Iterator<Item = (String, Setup)> {
    TabContour::ALL.iter().flat_map(|contour| {
        [0, 55, 100].into_iter().flat_map(move |strength| {
            [Density::Compact, Density::Regular].map(|density| {
                let what = format!("{contour:?} {strength} {density:?}");
                let setup = Setup {
                    density,
                    // Wide enough for four tabs with any slope.
                    width: 560.0,
                    ..Setup::of(*contour, strength)
                };
                (what, setup)
            })
        })
    })
}

/// The part of the row at `y` that is inside the outline of a tab.
fn inside(paint: &TabsPaint, span: [f32; 2], y: f32) -> [f32; 2] {
    let line = paint.climb(span);
    let crossings: Vec<f32> = (line.windows(2))
        .filter(|ends| (ends[0][1] - y) * (ends[1][1] - y) <= 0.0 && ends[0][1] != ends[1][1])
        .map(|ends| {
            let part = (y - ends[0][1]) / (ends[1][1] - ends[0][1]);
            ends[0][0] + (ends[1][0] - ends[0][0]) * part
        })
        .collect();
    let left = crossings.iter().copied().fold(f32::MAX, f32::min);
    [left, crossings.iter().copied().fold(f32::MIN, f32::max)]
}

#[test]
fn heights_follow_density_and_slopes_stay_on_the_panel() {
    for (what, setup) in setups() {
        let height = if setup.density == Density::Compact {
            24.0
        } else {
            28.0
        };
        for direction in ["ltr", "rtl"] {
            for selected in [0, 3] {
                let mut page = setup.open(App {
                    selected,
                    direction,
                    ..App::default()
                });
                assert_eq!(rect(&page, "tablist", 0)[3], height, "{what}");
                let paint = shown(&mut page);
                let width = rect(&page, "shaped-tabs", 0)[2];
                let span = paint.raised.unwrap();
                let clamped = paint.climb(span);
                let free = TabsPaint {
                    seen: [f32::MIN, f32::MAX],
                    ..paint
                };
                assert_eq!(
                    free.climb(span),
                    clamped,
                    "{what} {direction} {selected}: cut off"
                );
                assert!(
                    clamped
                        .iter()
                        .all(|[x, _]| (0.75..=width - 0.75).contains(x))
                );
            }
        }
    }
}

/// Also beside the raised tab, whose slopes come over the next one's side.
#[test]
fn no_label_is_under_a_slope() {
    let small = setups().map(|(what, setup)| {
        let width = 440.0;
        (format!("{what} small"), Setup { width, ..setup })
    });
    for (what, setup) in setups().chain(small) {
        for direction in ["ltr", "rtl"] {
            for selected in 0..4 {
                let mut page = setup.open(App {
                    selected,
                    direction,
                    ..App::default()
                });
                let paint = shown(&mut page);
                let [left, top, ..] = rect(&page, "shaped-tabs", 0);
                let raised = paint.raised.unwrap();
                for at in 0..4 {
                    let [x, y, width, height] = rect(&page, "shaped-tab-label", at);
                    let label = [x - left, x - left + width];
                    for y in [
                        y - top + 2.0,
                        y - top + height / 2.0,
                        y - top + height - 2.0,
                    ] {
                        let [near, far] = inside(&paint, raised, y);
                        let what = format!("{what} {direction} {selected}: label {at} at {y}");
                        if at == selected {
                            assert!(label[0] > near && label[1] < far, "{what}");
                        } else {
                            assert!(label[1] < near || label[0] > far, "{what}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn from_right_to_left_the_contour_is_mirrored() {
    let mut page = Setup::of(TabContour::Uneven, 55).open(App {
        direction: "rtl",
        ..App::default()
    });
    assert!(rect(&page, "tab", 0)[0] > rect(&page, "tab", 1)[0]);
    let paint = shown(&mut page);
    assert!(paint.mirrored);
    let span = paint.raised.unwrap();
    let line = paint.climb(span);
    let (left, right) = (span[0] - line[0][0], line[line.len() - 1][0] - span[1]);
    assert!(right > left + 2.0, "it climbs at the right: {left} {right}");
}

#[test]
fn long_names_get_shorter_before_the_strip_scrolls() {
    let page = Setup::default().open(App {
        names: LONG.to_vec(),
        ..App::default()
    });
    let strip = rect(&page, "tablist", 0);
    let last = rect(&page, "tab", 3);
    assert!(
        last[0] + last[2] <= strip[0] + strip[2] + 0.5,
        "all four fit"
    );
    for at in 0..4 {
        assert!(rect(&page, "shaped-tab-label", at)[2] > 30.0, "label {at}");
    }
    let page = Setup::default().open(App {
        names: MANY.to_vec(),
        ..App::default()
    });
    let last = rect(&page, "tab", 13);
    assert!(last[0] > strip[0] + strip[2], "these don't fit");
}

/// Also with the spacing that a reader may set by WCAG 1.4.12.
#[test]
fn in_a_small_window_short_names_stay_whole() {
    let cut = |names: &[&'static str], extra: &str| {
        let names = names.to_vec();
        let app = App {
            names,
            ..App::default()
        };
        let spaced = "main { width:240px !important; } \
            * { letter-spacing:0.12em !important; word-spacing:0.16em !important; }";
        let mut page = ring::with_more(&format!("{spaced} {extra}"), app);
        page.layout_at(480.0, 200.0);
        let report = page.conformance(&[]);
        let words = report.findings.iter();
        words.filter(|found| found.rule == Rule::Words).count()
    };
    let clip = ".shaped-tabs > .tablist .shaped-tab-label { text-overflow:clip !important; }";
    assert_eq!(cut(&MANY[..11], clip), 0);
    assert_eq!(cut(&LONG, ""), 0, "dots announce a shortened name");
    assert_eq!(cut(&LONG, clip), LONG.len(), "unmarked cuts are still found");
}

/// Nothing past the left edge can be scrolled to.
#[test]
fn from_right_to_left_all_the_tabs_fit() {
    for density in [Density::Compact, Density::Regular] {
        let page = Setup {
            width: 300.0,
            density,
            ..Setup::default()
        }
        .open(App {
            names: MANY[..8].to_vec(),
            direction: "rtl",
            ..App::default()
        });
        let strip = rect(&page, "tablist", 0);
        for at in 0..8 {
            let tab = rect(&page, "tab", at);
            assert!(tab[0] >= strip[0] - 0.5 && tab[2] >= 24.0, "{at}: {tab:?}");
        }
    }
}

/// Ordinary tabs may wrap; these have a panel to stand on.
#[test]
fn in_a_narrow_window_the_tabs_stay_on_one_row_where_others_wrap() {
    let app = || App {
        names: MANY.to_vec(),
        ..App::default()
    };
    let rows = |more: &str| {
        let page = ring::with_more(&format!("main {{ width:240px; }} {more}"), app());
        let tops = (0..MANY.len()).map(|at| rect(&page, "tab", at)[1] as i32);
        tops.collect::<std::collections::BTreeSet<_>>().len()
    };
    assert_eq!(rows(".tablist { flex-wrap: wrap; }"), 1);
    let stronger = ".shaped-tabs.shaped-tabs > .tablist { flex-wrap: wrap; }";
    assert!(rows(stronger) > 1, "the test can tell rows apart");
}

#[test]
fn a_tab_that_is_scrolled_partly_out_is_cut_off_with_the_strip() {
    let mut page = Setup::default().open(App {
        names: MANY.to_vec(),
        selected: 0,
        ..App::default()
    });
    let resting = shown(&mut page).raised.unwrap();
    let [x, y, ..] = rect(&page, "tablist", 0);
    for by in [30.0, 60.0, 400.0] {
        page.set_press_clock(0.0);
        page.wheel_at(x + 20.0, y + 10.0, by, 0.0);
        let scrolled = page.element_scroll(find(&page, "tablist", 0)).0;
        assert!(scrolled > 0.0);
        let paint = shown(&mut page);
        let raised = paint.raised.unwrap();
        assert!(
            near(raised, resting.map(|x| x - scrolled)),
            "it goes along at once"
        );
        let line = paint.climb(raised);
        assert!(
            line.iter()
                .all(|[x, _]| *x >= paint.seen[0] && *x <= paint.seen[1])
        );
    }
}

/// The raised part ends there in a line of the same colour as the name.
#[test]
fn a_name_that_is_scrolled_out_stays_clear_of_the_edge() {
    let at = |by: f32, more: &str| {
        let app = App {
            names: MANY.to_vec(),
            selected: 0,
            ..App::default()
        };
        let mut page = ring::with_more(more, app);
        let strip = rect(&page, "tablist", 0);
        page.wheel_at(strip[0] + 20.0, strip[1] + 10.0, by, 0.0);
        page.set_press_clock(0.0);
        (strip, picture::Picture::of(page.capture_portable()))
    };
    let no_names = ".shaped-tab-label { color: transparent; }";
    let mut names_seen = 0;
    for by in 20..70 {
        let (strip, with) = at(by as f32, "");
        let (_, without) = at(by as f32, no_names);
        let [left, top, _, height] = strip.map(|side| side as usize);
        for y in top..top + height {
            for x in left..left + 60 {
                let is_name = with.at(x, y) != without.at(x, y);
                names_seen += usize::from(is_name);
                assert!(!is_name || x >= left + 2, "{by}: a name at {x}, {y}");
            }
        }
    }
    assert!(names_seen > 0, "the test can see names");
}

#[test]
fn a_tab_that_goes_or_a_strip_without_a_selection_leaves_a_plain_panel() {
    let mut page = Setup::default().open(App::default());
    page.update(|app| app.selected = 99);
    assert_eq!(shown(&mut page).raised, None);
    page.update(|app| {
        app.names.truncate(1);
        app.selected = 0;
    });
    assert!(near(shown(&mut page).raised.unwrap(), span(&page, 0)));
    page.update(|app| app.vertical = true);
    assert!(page.leaves().descriptions().is_empty());
}
