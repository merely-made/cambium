use super::*;
use crate::test_page::{Page, PageView};

#[derive(Default)]
struct App {
    shown: History,
    asked: Vec<HistoryAct>,
}

fn view(app: &App) -> PageView<App> {
    let words = HistoryWords::default();
    Box::new(history_view(&app.shown, &words, |app: &mut App, act| {
        app.asked.push(act);
        app.shown.act(act);
    }))
}

fn click(at: u64, key: &str) -> InteractionRecord {
    let step = Step::Click {
        button: PointerButton::Primary,
        count: 1,
    };
    let mut record = InteractionRecord::new(Duration::from_millis(at), Route::Pointer, step);
    record.took = Duration::from_micros(1_240);
    record.outcome = Outcome::Handled(By::View);
    record.target = Some(TargetRef {
        part: PartRef {
            role: Some("button"),
            key: Some(key.into()),
        },
        ..TargetRef::default()
    });
    record
}

fn page(limits: HistoryLimits) -> Page<App> {
    let mut shown = History::new(limits);
    shown.record(click(1_000, "save"));
    shown.presented(7);
    shown.record(click(2_500, "send"));
    let asked = Vec::new();
    Page::new(App { shown, asked }, view)
}

fn cells(page: &Page<App>) -> Vec<String> {
    let nodes = page.within(page.runner.root()).into_iter();
    let dom = page.runner.dom();
    let is_cell = |node: &genet_scripted_dom::NodeId| {
        use layout_dom_api::LayoutDom as _;
        let dom = dom.borrow();
        dom.element_name(*node)
            .is_some_and(|name| &*name.local == "td")
    };
    nodes.filter(is_cell).map(|node| page.text(node)).collect()
}

fn status(page: &Page<App>) -> String {
    let [status] = page.all("status")[..] else {
        panic!("one status");
    };
    page.text(status)
}

#[test]
fn the_newest_record_is_on_top_and_says_all_there_is() {
    let page = page(HistoryLimits::default());
    let shown = cells(&page);
    let handled = "handled by the view";
    assert_eq!(
        shown,
        [
            [
                "2.50 s",
                "1.2 ms",
                "pointer",
                "click",
                "button #send",
                handled,
                ""
            ],
            [
                "1.00 s",
                "1.2 ms",
                "pointer",
                "click",
                "button #save",
                handled,
                "7"
            ],
        ]
        .concat()
    );
}

#[test]
fn a_person_sees_that_details_are_kept_and_stops_it() {
    let mut page = page(HistoryLimits::default());
    assert_eq!(status(&page), "");
    let keep = page.find("button", "Keep details");
    page.click(keep);
    assert!(status(&page).starts_with("Details are being kept"));
    let stop = page.find("button", "Stop keeping details");
    page.click(stop);
    assert_eq!(status(&page), "");
    assert_eq!(page.state().asked, [HistoryAct::Arm, HistoryAct::Disarm]);
}

#[test]
fn a_history_can_be_cleared_and_says_what_is_missing() {
    let one = HistoryLimits {
        records: 1,
        ..HistoryLimits::default()
    };
    let mut page = page(one);
    let text = page.text(page.runner.root());
    assert!(text.contains("The last 1 steps of the last 10 minutes, in this window only."));
    assert!(text.contains("1 older step is gone."), "{text}");
    let clear = page.find("button", "Clear");
    page.click(clear);
    assert_eq!(cells(&page), [""; 0]);
    let clear = page.find("button", "Clear");
    assert_eq!(page.attr(clear, "disabled").as_deref(), Some(""));
    let text = page.text(page.runner.root());
    assert!(text.contains("Nothing yet.") && text.contains("0 older steps are gone."));
}

#[test]
fn a_history_that_is_off_says_so() {
    let page = page(HistoryLimits::OFF);
    assert!(
        page.text(page.runner.root())
            .contains("No history is kept.")
    );
    let keep = page.find("button", "Keep details");
    assert_eq!(page.attr(keep, "disabled").as_deref(), Some(""));
}

#[test]
fn a_copy_is_out_of_date_after_each_change_and_only_then() {
    let mut history = History::new(HistoryLimits::default());
    let mut changes = |act: &mut dyn FnMut(&mut History)| {
        let before = history.revision();
        act(&mut history);
        history.revision() != before
    };
    assert!(changes(&mut |history| history.record(click(1, "save"))));
    assert!(changes(&mut |history| history.presented(1)));
    assert!(
        !changes(&mut |history| history.presented(2)),
        "it has its frame"
    );
    assert!(
        !changes(&mut History::leave_out),
        "one for each move would never rest"
    );
    assert!(changes(&mut History::arm));
    assert!(!changes(&mut History::arm));
    assert!(changes(&mut History::disarm));
    assert!(changes(&mut History::clear));
}
