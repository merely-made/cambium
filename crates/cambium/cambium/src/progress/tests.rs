use genet_scripted_dom::NodeId;

use super::*;
use crate::test_page::{Page, PageView};

fn shows(progress: &Progress) -> PageView<Progress> {
    Box::new(progress_bar(progress))
}

fn gauges(gauge: &Meter) -> PageView<Meter> {
    Box::new(meter(gauge))
}

/// What a bar says: its value, the bounds and the words for them.
fn says<State>(page: &Page<State>, bar: NodeId) -> [Option<String>; 4] {
    [
        "aria-valuenow",
        "aria-valuemin",
        "aria-valuemax",
        "aria-valuetext",
    ]
    .map(|name| page.attr(bar, name))
}

fn all(says: [&str; 4]) -> [Option<String>; 4] {
    says.map(|word| Some(word.to_owned()))
}

fn width<State>(page: &Page<State>, bar: NodeId) -> Option<String> {
    page.attr(page.within(bar)[1], "style")
}

#[test]
fn it_says_how_much_is_done() {
    let mut page = Page::new(Progress::new("Copying", Some(3.0), 8.0), shows);
    let bar = page.the("progressbar");
    assert_eq!(page.name(bar), "Copying");
    assert_eq!(says(&page, bar), all(["3", "0", "8", "37%"]));
    assert_eq!(width(&page, bar).as_deref(), Some("width:37.5%"));

    page.runner.update(|progress| progress.done = Some(7.999));
    assert_eq!(
        says(&page, bar)[3].as_deref(),
        Some("99%"),
        "not all is done"
    );
    page.runner.update(|progress| progress.done = Some(9.0));
    assert_eq!(says(&page, bar), all(["8", "0", "8", "100%"]));
    page.runner.update(|progress| {
        progress.done = Some(3.0);
        progress.text = Some("3 of 8 files".into());
    });
    assert_eq!(says(&page, bar)[3].as_deref(), Some("3 of 8 files"));
}

#[test]
fn it_claims_nothing_while_nobody_can_tell() {
    for (done, whole) in [
        (None, 8.0),
        (Some(1.0), 0.0),
        (Some(f64::NAN), 8.0),
        (Some(1.0), f64::INFINITY),
    ] {
        let page = Page::new(Progress::new("Copying", done, whole), shows);
        let bar = page.the("progressbar");
        assert_eq!(
            says(&page, bar),
            [None, None, None, None],
            "{done:?} of {whole}"
        );
        assert_eq!(page.attr(bar, "data-amount").as_deref(), Some("unknown"));
        assert_eq!(page.name(bar), "Copying");
    }
}

#[test]
fn its_status_is_there_before_it_says_anything() {
    let mut page = Page::new(Progress::new("Copying", Some(3.0), 8.0), shows);
    let status = page.the("status");
    assert_eq!(page.text(status), "");
    page.runner
        .update(|progress| progress.status = Some("Copied 8 files".into()));
    assert_eq!(page.the("status"), status);
    assert_eq!(page.text(status), "Copied 8 files");
}

#[test]
fn a_bare_one_keeps_its_name() {
    let page = Page::new(Progress::new("Copying", Some(3.0), 8.0).bare(), shows);
    let bar = page.the("progressbar");
    assert_eq!(page.name(bar), "Copying");
    assert_eq!(page.text(page.runner.root()), "");
}

#[test]
fn a_gauge_says_what_its_value_means() {
    let disk = Meter::new("Disk", 40.0, 0.0, 200.0).with_bands([
        Band::new(0.0, "", StatusSeverity::Quiet),
        Band::new(150.0, "Nearly full", StatusSeverity::Warning),
        Band::new(190.0, "Full", StatusSeverity::Refused),
    ]);
    let mut page = Page::new(disk, gauges);
    let gauge = page.the("meter");
    let severity = |page: &Page<Meter>| page.attr(gauge, "data-severity").unwrap_or_default();
    assert_eq!(page.name(gauge), "Disk");
    assert_eq!(says(&page, gauge), all(["40", "0", "200", "20%"]));
    assert_eq!(severity(&page), "quiet");

    page.runner.update(|disk| disk.value = 150.0);
    assert_eq!(says(&page, gauge)[3].as_deref(), Some("75%, Nearly full"));
    assert_eq!(severity(&page), "warning");
    page.runner.update(|disk| {
        disk.value = 230.0;
        disk.text = ValueText::Unit(" GB".into());
    });
    assert_eq!(says(&page, gauge), all(["200", "0", "200", "200 GB, Full"]));
    assert_eq!(severity(&page), "refused");
    assert_eq!(width(&page, gauge).as_deref(), Some("width:100%"));
    assert!(
        page.text(page.runner.root()).contains("200 GB, Full"),
        "colour is not all"
    );
}
