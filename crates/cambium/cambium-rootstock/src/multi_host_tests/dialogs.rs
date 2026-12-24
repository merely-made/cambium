//! A dialog and a tip belong to the window they are in.
use super::*;
use crate::Duration;
use cambium::{FocusScope, HoverContent, button, focus_scope, on_hover_content};

fn view(app: &App) -> Child {
    let count = button("count", |app: &mut App, _| app.clicks += 1);
    let count = on_hover_content(count, |app: &mut App, content: HoverContent| {
        app.a_note = format!("tip {}", content.shown);
    });
    let dialog = (app.b_note == "ask").then(|| {
        let close = button("close", |app: &mut App, _| app.b_note.clear());
        focus_scope(el("div", close).attr("role", "dialog"), FocusScope::modal())
    });
    Box::new(el("div", (count, dialog)))
}

#[test]
fn a_dialog_and_a_tip_keep_to_their_own_window() {
    let (mut multi, a, b) = multi();
    let s = HostState::new();
    let wake = HostWake::new(s.wake_pending.clone(), Arc::new(|| {}));
    let host = Host::new(HostOptions::default(), None, HostHooks::inert(), s, wake);
    let asks = multi.open(Box::new(view) as Logic, host);
    for id in [a, b, asks] {
        layout_at(&mut multi, id, 400.0, 300.0);
    }
    let start = crate::Instant::now();
    let half = Duration::from_millis(500);
    let hover = |multi: &mut Multi, id| {
        multi
            .with_window(id, |host| {
                host.pointer_moved(5.0, 5.0);
                host.run_wakes(start)
            })
            .unwrap()
    };
    assert_eq!(hover(&mut multi, a), None);
    assert_eq!(hover(&mut multi, asks), Some(half));
    let wake = |multi: &mut Multi, id| {
        multi
            .with_window(id, |host| host.run_wakes(start + half))
            .unwrap()
    };
    assert_eq!(wake(&mut multi, a), None);
    assert_eq!(multi.state().a_note, "");
    wake(&mut multi, asks);
    assert_eq!(multi.state().a_note, "tip true");

    multi
        .with_window(asks, |host| {
            host.s
                .runner
                .as_mut()
                .unwrap()
                .update(|app| app.b_note = "ask".into());
        })
        .unwrap();
    for id in [a, b, asks] {
        layout_at(&mut multi, id, 400.0, 300.0);
    }
    for (id, clicks) in [(asks, 0), (a, 1), (b, 2)] {
        let dom = multi.dom();
        let root = multi.window_root(id).unwrap();
        let count = find(&dom.borrow(), root, "count").unwrap();
        let (x, y, _, _) = painted(&mut multi, id, count).unwrap();
        multi
            .with_window(id, |host| {
                host.pointer_moved(x + 2.0, y + 2.0);
                host.click();
                host.release();
            })
            .unwrap();
        assert_eq!(multi.state().clicks, clicks);
    }
}
