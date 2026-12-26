use std::sync::Arc;

use cambium::{
    AnyView, BUTTON_SHOWS_ATTRIBUTE, ButtonKind, El, Focusable, GenetCtx, GenetElement, OnClick,
    PointerClick, SHAPED_BUTTON_CSS, ShapedButton, TextInput, button, button_group, el, focusable,
    on_wheel, shaped_button, text_field_typed,
};

use super::*;
use crate::{HostHooks, HostOptions, HostState, HostWake, Runner, ScriptedDom};

mod words;

type Built = Box<dyn AnyView<TextInput, (), GenetCtx, GenetElement>>;
type Make = fn(&TextInput) -> Built;
type Shown = Host<TextInput, Make, Built>;

const SHEET: &str = "main { display:block; background:#fff; color:#000; height:400px; } \
    button, div, [role=textbox] { display:block; width:100px; height:30px; } \
    [role=textbox] { border:1px solid #333; } \
    .faint { color:#999; } .small { width:12px; height:12px; font-size:8px; } \
    .bare { border:0; } .gone { display:none; } \
    .lid { position:absolute; left:0; top:0; width:300px; height:200px; } \
    .tall { height:900px; } .shut { background:#eee; } .box { border:2px solid #333; } \
    :focus-visible { outline:2px solid #000; outline-offset:2px; } \
    .bald:focus-visible { outline:0; } .pale:focus-visible { outline-color:#ccc; } \
    .hued:focus-visible { outline:0; background:#036; color:#fff; } \
    .dark { background:#036; color:#fff; } \
    .worded:focus-visible { outline-color:currentColor; } \
    .inside:focus-visible { outline:2px solid currentColor; outline-offset:-2px; } \
    .picture { background:linear-gradient(#fff, #eee); } \
    .mark { position:absolute; width:14px; height:14px; border:2px solid #333; } \
    .barred { box-shadow:inset 3px 0 0 #036; } .light { border-color:#ddd; } .heavy { font-weight:bold; } .grip > div { position:absolute; left:0; top:0; } \
    .grip { position:relative; } .most { width:90px; } .part { width:30px; } \
    .before::before { content:\"\"; position:absolute; width:14px; height:14px; \
    border:2px solid #333; } .twig { margin-left:17px; width:283px; } \
    .branch { width:300px; height:auto; padding-bottom:30px; } \
    .low { padding:30px 0 0; } .low > .twig { height:40px; } .last { bottom:0; }";

fn host_of(make: Make) -> Shown {
    let mut held: HostState<TextInput, Make, Built> = HostState::new();
    held.shared.sheet = format!("{SHAPED_BUTTON_CSS}{SHEET}");
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    held.runner = Some(Runner::new(dom, make, TextInput::new("Ada")));
    let wake = HostWake::new(held.wake_pending.clone(), Arc::new(|| {}));
    Host::new(HostOptions::default(), None, HostHooks::inert(), held, wake)
}

fn report(make: Make, waivers: &[Waiver]) -> Report {
    let mut host = host_of(make);
    assert!(
        host.conformance(None, &[]).is_none(),
        "nothing is laid out yet"
    );
    host.relayout(640.0, 480.0);
    host.conformance(None, waivers).expect("laid out")
}

fn found(make: Make) -> Vec<String> {
    let findings = report(make, &[]).findings;
    findings.iter().map(ToString::to_string).collect()
}

fn page(holds: impl meristem::ViewSequence<TextInput, (), GenetCtx, GenetElement>) -> Built {
    Box::new(el("main", holds).attr("lang", "en"))
}

type Pressed = fn(&mut TextInput, PointerClick);

fn press(words: &str) -> Focusable<OnClick<El<String, TextInput, ()>, TextInput, (), Pressed>> {
    button(words, (|_, _| {}) as Pressed)
}

#[test]
fn a_window_in_order_has_no_findings() {
    let report = report(
        |_| {
            page((
                press("Save"),
                el::<_, TextInput, ()>("h1", "Notes"),
                text_field_typed(&TextInput::new("Ada")).attr("aria-label", "Name"),
            ))
        },
        &[],
    );
    assert_eq!(report.to_string(), "");
}

#[test]
fn each_fact_is_found_where_it_is() {
    let cases: [(Make, &[&str]); 17] = [
        (
            |_| page(press("Save").attr("class", "faint")),
            &["contrast"],
        ),
        (
            |_| {
                page((
                    press("A").attr("class", "small"),
                    press("B").attr("class", "small"),
                ))
            },
            &["target-size", "target-size"],
        ),
        (
            |_| {
                page((
                    press("Save"),
                    el::<_, TextInput, ()>("div", ()).attr("class", "lid shut"),
                ))
            },
            &["focus-covered"],
        ),
        // It can be seen through.
        (
            |_| {
                page((
                    press("Save"),
                    el::<_, TextInput, ()>("div", ()).attr("class", "lid"),
                ))
            },
            &[],
        ),
        (
            |_| {
                page(focusable(
                    el::<_, TextInput, ()>("div", "Save").attr("role", "button"),
                ))
            },
            &["route"],
        ),
        (
            |_| page(press("Save").attr("aria-controls", "nothing")),
            &["reference"],
        ),
        (
            |_| page(press("Done").attr("aria-label", "Close")),
            &["label-in-name"],
        ),
        (
            |_| {
                let field = text_field_typed(&TextInput::new(""));
                page(field.attr("aria-label", "Name").attr("class", "bare"))
            },
            &["contrast"],
        ),
        (|_| page(press("Save").attr("class", "gone")), &["focus"]),
        (
            |_| page(press("Save").attr("class", "bald")),
            &["focus-visible"],
        ),
        (|_| page(press("Save").attr("class", "pale")), &["contrast"]),
        (|_| page(press("Save").attr("class", "hued")), &[]),
        (|_| page(press("Save").attr("class", "worded")), &[]),
        (|_| page(press("Save").attr("class", "inside")), &[]),
        (|_| page(press("Save").attr("class", "dark inside")), &[]),
        // The caret shows where the focus is.
        (
            |_| {
                let field = text_field_typed(&TextInput::new("Ada"));
                page(field.attr("aria-label", "Name").attr("class", "bald"))
            },
            &[],
        ),
        (
            |_| {
                let toggle = el::<_, TextInput, ()>("div", "On").attr("role", "checkbox");
                page(focusable(toggle.attr("class", "box")))
            },
            &["required-state", "route"],
        ),
    ];
    let mut wrong = Vec::new();
    for (at, (make, wanted)) in cases.into_iter().enumerate() {
        let found = found(make);
        let rules: Vec<&str> = found
            .iter()
            .filter_map(|line| line.split(':').next())
            .collect();
        if !wanted.iter().all(|rule| rules.contains(rule)) || rules.len() != wanted.len() {
            wrong.push(format!("{at}: wanted {wanted:?}, found {found:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn found_by(rule: Rule, make: Make) -> Vec<String> {
    let findings = report(make, &[]).findings.into_iter();
    let findings = findings.filter(|found| found.rule == rule);
    findings.map(|found| found.name).collect()
}

fn control(role: &str, holds: Built) -> Built {
    let control = el::<_, TextInput, ()>("div", holds).attr("role", role.to_owned());
    Box::new(control.attr("aria-label", role.to_owned()))
}

fn mark(class: &str) -> Built {
    Box::new(el::<_, TextInput, ()>("span", ()).attr("class", class.to_owned()))
}

#[test]
fn what_shows_a_control_counts_wherever_it_is_painted() {
    fn words() -> Built {
        Box::new(el::<_, TextInput, ()>("span", "On"))
    }
    fn grip(class: &str) -> Built {
        let sliders = ["slider", "slider"].map(|role| control(role, mark("")));
        let class = format!("grip {class}");
        Box::new(el::<_, TextInput, ()>("div", Vec::from(sliders)).attr("class", class))
    }
    let faint = |make| found_by(Rule::Contrast, make);
    assert!(faint(|_| page(control("checkbox", mark("mark")))).is_empty());
    let light = faint(|_| page(control("checkbox", mark("mark light"))));
    assert_eq!(light, ["checkbox"]);
    assert_eq!(faint(|_| page(control("checkbox", words()))), ["checkbox"]);
    assert!(faint(|_| page(control("spinbutton", words()))).is_empty());
    assert_eq!(
        faint(|_| page(control("spinbutton", mark("")))),
        ["spinbutton"]
    );
    assert!(faint(|_| page(grip("box"))).is_empty());
    assert_eq!(faint(|_| page(grip(""))), ["slider", "slider"]);
}

/// Its ring isn't in the style sheet: a leaf paints it, by what the button is doing.
#[test]
fn a_drawn_button_is_looked_at_with_the_ring_it_draws() {
    fn drawn(kind: ButtonKind, words: &str) -> ShapedButton<String, TextInput, (), Pressed> {
        shaped_button(kind, words, (|_, _| {}) as Pressed)
    }
    let good: [Make; 2] = [
        |_| {
            let kinds = [
                ButtonKind::Ordinary,
                ButtonKind::Primary,
                ButtonKind::Toolbar,
            ];
            page(Vec::from(kinds.map(|kind| drawn(kind, kind.name()))))
        },
        |_| {
            let buttons = (
                drawn(ButtonKind::Ordinary, "Leave"),
                drawn(ButtonKind::Primary, "Save"),
            );
            page(button_group("What to do", buttons))
        },
    ];
    for make in good {
        assert_eq!(found(make), Vec::<String>::new());
    }
    // This one looks the same with the focus and without.
    let unmarked = found_by(Rule::FocusVisible, |_| {
        let shown = drawn(ButtonKind::Ordinary, "Shown");
        page((
            shown.attr(BUTTON_SHOWS_ATTRIBUTE, "focus"),
            drawn(ButtonKind::Ordinary, "Save"),
        ))
    });
    assert_eq!(unmarked, ["Shown"]);
}

#[test]
fn a_target_has_what_the_ones_in_it_leave() {
    fn around(role: &str, class: &str, selected: bool) -> Built {
        let inner = press("Edit").attr("class", class.to_owned());
        let around = el::<_, TextInput, ()>("div", inner).attr("role", role.to_owned());
        let around = around.attr("aria-label", role.to_owned());
        let mut around = around.attr("tabindex", "-1");
        if selected {
            around = around.attr("aria-selected", "false");
        }
        Box::new(cambium::on_click(around, |_: &mut TextInput, _| {}))
    }
    let small = |make| found_by(Rule::TargetSize, make);
    assert!(small(|_| page(around("button", "part", false))).is_empty());
    assert_eq!(small(|_| page(around("button", "most", false))), ["button"]);
    assert!(small(|_| page(around("button", "", false))).is_empty());
    // A press beside what is in a cell only goes there, unless the cell itself can be chosen.
    assert!(small(|_| page(around("gridcell", "most", false))).is_empty());
    assert_eq!(
        small(|_| page(around("gridcell", "most", true))),
        ["gridcell"]
    );
}

#[test]
fn a_state_shows_by_more_than_its_colour() {
    fn pages(selected: &str) -> Built {
        let tab = |words: &str, class: Option<&str>| {
            let class = class.map(|class| format!("page {class}"));
            el::<_, TextInput, ()>("div", words.to_owned())
                .attr("role", "tab")
                .attr("aria-selected", class.is_some().to_string())
                .attr("class", class.unwrap_or_else(|| "page".into()))
        };
        let tabs = (
            tab("One", None),
            tab("Two and more", Some(selected)),
            tab("Three", None),
        );
        page(el("div", tabs).attr("role", "tablist"))
    }
    // A branch of a tree shows it in its own row, over its twigs.
    fn rivers(selected: &str) -> Built {
        let row = |words: &str, class: &str| {
            el::<_, TextInput, ()>("div", words.to_owned()).attr("class", class.to_owned())
        };
        let branch = |words: &str, class: Option<&str>| {
            let twigs = ["Rhine", "Rhone", "Oder"].into_iter();
            let twigs = twigs.map(|name| row(name, "").attr("role", "treeitem"));
            let twigs: Vec<_> = twigs.collect();
            let parts = (row(words, class.unwrap_or("")), twigs);
            let branch = el::<_, TextInput, ()>("div", parts).attr("role", "treeitem");
            let branch = branch.attr("aria-selected", class.is_some().to_string());
            branch.attr("aria-label", words.to_owned()).attr("class", "branch")
        };
        let branches = (branch("Rivers", Some(selected)), branch("Canals", None));
        page(el("div", branches).attr("role", "tree").attr("class", "branch"))
    }
    let cases: [(Make, usize); 9] = [
        (|_| pages(""), 1),
        (|_| pages("shut"), 1),
        (|_| pages("dark"), 0),
        (|_| pages("box"), 0),
        (|_| pages("heavy"), 0),
        // A frame around it as wide as its words, and one that nearly nobody sees.
        (|_| pages("part box"), 0),
        (|_| pages("box light"), 1),
        (|_| rivers("shut"), 1),
        (|_| rivers("barred"), 0),
    ];
    for (at, (make, expected)) in cases.into_iter().enumerate() {
        let found = found_by(Rule::StateVisible, make);
        assert_eq!(found.len(), expected, "{at}: {found:?}");
    }
}

#[test]
fn a_branch_has_the_row_that_its_twigs_leave() {
    fn branch(twigs: usize, class: &str) -> Built {
        let twig = |_| press("Edit").attr("class", "twig");
        let twigs: Vec<_> = (0..twigs).map(twig).collect();
        let branch = el::<_, TextInput, ()>("div", twigs).attr("role", "treeitem");
        let branch = branch.attr("aria-label", "Rivers");
        let branch = branch.attr("class", format!("branch {class}"));
        page(cambium::on_click(branch, |_: &mut TextInput, _| {}))
    }
    // Its row is lower than theirs. Then it comes last, out of view of the first of them.
    for make in [(|_| branch(2, "low")) as Make, |_| branch(20, "")] {
        let small = found_by(Rule::TargetSize, make);
        assert!(small.is_empty(), "{small:?}");
    }
}

#[test]
fn what_the_commands_do_not_tell_is_named_as_unmeasured() {
    // Words over a picture, and an edge of which nobody knows whose it is.
    let words: Make = |_| page(press("Save").attr("class", "picture"));
    let edge: Make = |_| {
        let state = |control: El<Built, TextInput, ()>| control.attr("aria-checked", "false");
        let control = el::<_, TextInput, ()>("div", mark("before")).attr("role", "checkbox");
        let control = state(control).attr("aria-label", "Rivers");
        page(cambium::on_click(control, |_: &mut TextInput, _| {}))
    };
    for make in [words, edge] {
        let report = report(make, &[]);
        let contrast = |rule: &Rule| *rule == Rule::Contrast;
        assert!(
            !report.findings.iter().any(|found| contrast(&found.rule)),
            "{report}"
        );
        assert!(report.unchecked.iter().any(contrast), "{report}");
    }
}

#[test]
fn what_is_out_of_view_is_looked_at_and_the_window_stays_where_it_is() {
    let mut host = host_of(|_| {
        let between = || el::<_, TextInput, ()>("div", ()).attr("class", "tall");
        let faint = el::<_, TextInput, ()>("div", "Faint").attr("class", "faint");
        let far = press("Far").attr("class", "bald");
        let small = |words| press(words).attr("class", "small");
        let targets = (small("One"), small("Two"));
        page((press("Near"), between(), faint, between(), far, targets))
    });
    host.relayout(640.0, 480.0);
    let report = host.conformance(None, &[]).expect("laid out");
    let found = report.findings.iter();
    let found: Vec<(Rule, &str)> = found.map(|found| (found.rule, &*found.name)).collect();
    let wanted = [
        (Rule::Contrast, "Faint"),
        (Rule::FocusVisible, "Far"),
        (Rule::TargetSize, "One"),
        (Rule::TargetSize, "Two"),
    ];
    assert_eq!(found, wanted, "{report}");
    let layout = host.s.layout.as_ref().expect("laid out");
    assert_eq!(layout.viewport_scroll(), (0.0, 0.0));
}

#[test]
fn what_no_scrolling_shows_is_found() {
    /// A button in a wide row, which lies in boxes that each do something else with what is too wide.
    fn row(left: u32, boxes: &[&str]) -> Built {
        let far = press("Far").attr("style", format!("margin-left:{left}px"));
        let row = el::<_, TextInput, ()>("div", far).attr("style", "width:800px;height:40px");
        let within = |inner: Built, style: &&str| -> Built {
            let style = format!("height:60px;{style}");
            Box::new(el::<_, TextInput, ()>("div", inner).attr("style", style))
        };
        page(boxes.iter().fold(Box::new(row) as Built, within))
    }
    fn wheeled(inner: Built) -> Built {
        Box::new(on_wheel(inner, |_: &mut TextInput, _| ()))
    }
    fn tall(style: &str) -> Built {
        let space = el::<_, TextInput, ()>("div", ()).attr("style", style.to_owned());
        page((press("Near"), space))
    }
    let cut = "has 50 px of its width out of view, wherever it is scrolled to";
    let wide = "is 60 px too wide, so the window scrolls sideways as well as down";
    let cases: [(Make, &[(&str, &str)]); 12] = [
        (|_| row(250, &["width:300px;overflow:hidden"]), &[("Far", cut)]),
        // The app moves what is in there, but not the box itself.
        (|_| wheeled(row(250, &["width:300px;overflow:hidden"])), &[]),
        (
            |_| {
                let row = wheeled(row(0, &["width:100px;margin-left:250px;overflow:hidden"]));
                let cut = el::<_, TextInput, ()>("div", row);
                page(cut.attr("style", "width:300px;height:60px;overflow:hidden"))
            },
            &[("Far", cut)],
        ),
        (|_| row(250, &["width:300px;overflow:auto"]), &[]),
        // The inner box scrolls all of it into the part of itself that the outer one shows.
        (|_| row(250, &["width:400px;overflow:auto", "width:300px;overflow:hidden"]), &[]),
        (|_| row(650, &["width:400px;overflow:auto", "width:300px;overflow:hidden"]), &[("Far", cut)]),
        (|_| row(0, &["width:300px;margin-left:-50px"]), &[("Far", cut)]),
        // The window itself scrolls. It may do that in one direction.
        (|_| row(250, &["width:300px"]), &[]),
        (|_| tall("height:900px"), &[]),
        (|_| tall("height:900px;width:700px"), &[("", wide)]),
        (
            |_| {
                let space = el::<_, TextInput, ()>("div", ()).attr("style", "height:900px");
                let far = press("Far").attr("style", "margin-left:600px;width:100px");
                page((space, far))
            },
            &[("Far", wide)],
        ),
        // What is larger than its place is seen bit by bit.
        (|_| page(press("All").attr("style", "height:900px")), &[]),
    ];
    for (at, (make, wanted)) in cases.into_iter().enumerate() {
        let found = report(make, &[]).findings.into_iter();
        let found = found.filter(|found| found.rule == Rule::Reflow);
        let found: Vec<_> = found.map(|found| (found.name, found.measured)).collect();
        let found: Vec<_> = found.iter().map(|(name, said)| (&**name, &**said)).collect();
        assert_eq!(found, wanted, "{at}");
    }
}

/// The mark of a tall slider may be at the end that the window cuts off.
#[test]
fn a_control_is_judged_by_the_view_that_shows_the_most_of_it() {
    fn slider(mark_class: &str) -> Built {
        let space = el::<_, TextInput, ()>("div", ()).attr("style", "height:400px");
        let held = el::<_, TextInput, ()>("div", mark(mark_class))
            .attr("role", "slider")
            .attr("aria-label", "Level")
            .attr("style", "position:relative;height:200px");
        page((space, held))
    }
    let faint = |make| found_by(Rule::Contrast, make);
    assert!(faint(|_| slider("mark last")).is_empty());
    assert_eq!(faint(|_| slider("mark last light")), ["Level"]);
}

#[test]
fn a_part_of_a_window_is_checked_alone() {
    let mut host = host_of(|_| {
        let faint = |words| press(words).attr("class", "faint bald");
        let between = el::<_, TextInput, ()>("div", ()).attr("class", "tall");
        page((faint("One"), between, faint("Two")))
    });
    host.relayout(640.0, 480.0);
    let whole = host.conformance(None, &[]).expect("laid out").findings;
    assert_eq!(whole.len(), 4, "{whole:?}");
    for one in &whole {
        let part = Some((one.tree, one.node));
        let report = host.conformance(part, &[]).expect("laid out");
        let mut there = whole.clone();
        there.retain(|other| other.node == one.node);
        assert_eq!((report.nodes, report.findings), (1, there));
    }
    let gone = Some((whole[0].tree, accesskit::NodeId(u64::MAX)));
    assert_eq!(host.conformance(gone, &[]).expect("laid out").nodes, 0);
}

#[test]
fn a_check_that_was_asked_for_waits_for_the_first_layout() {
    let mut host = host_of(|_| page(press("Save")));
    let receipt = ConformanceReceipt::default();
    host.s.pending_checks.push(QueuedCheck {
        part: None,
        waivers: Vec::new(),
        receipt: receipt.clone(),
    });
    host.drain_pointer();
    assert!(receipt.take().is_none());
    host.relayout(640.0, 480.0);
    host.drain_pointer();
    assert!(receipt.take().is_some());
    assert!(receipt.take().is_none());
}
