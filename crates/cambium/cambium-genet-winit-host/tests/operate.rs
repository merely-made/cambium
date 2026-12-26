//! Scripts that find a control by role and name, and use it the way a person does.
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use cambium::{
    AnyView, ExpandEvent, FocusScope, GenetCtx, GenetElement, Slider, TextInput, button, el,
    focus_scope, lens, on_expand, slider, text_field_typed,
};
use cambium_genet_winit_host::{Harness, HostHooks, Init, inert_hooks};
use taproot::{Outcome, ProbeSnapshot, Scenario};

#[derive(Default)]
struct Page {
    log: Vec<&'static str>,
    name: TextInput,
    code: TextInput,
    level: Slider,
    asks: bool,
    open: bool,
    veil: bool,
    /// How far along the button is that never stands still.
    glides: usize,
    /// When what comes late is there.
    frames: usize,
}

type Child = Box<dyn AnyView<Page, (), GenetCtx, GenetElement>>;
type Logic = fn(&Page) -> Child;

const SHEET: &str = "main { position: relative; }
    button, [role] { display: block; width: 120px; height: 24px; }
    .gone { width: 0; height: 0; padding: 0; border: none; }
    .scroller { height: 48px; overflow: auto; } .spacer { height: 300px; }
    .veil { position: absolute; left: 0; top: 24px; width: 120px; height: 24px; }";

fn press(label: &'static str) -> impl cambium::ElementView<Page, ()> {
    button(label, move |page: &mut Page, _| page.log.push(label))
}

fn page(page: &Page) -> Child {
    let field =
        |input: &TextInput, label: &'static str| text_field_typed(input).attr("aria-label", label);
    let mut code = page.code.clone();
    code.set_read_only(true);
    Box::new(el(
        "main",
        (
            (press("Save"), press("Buried")),
            page.veil
                .then(|| el("div", ()).attr("class", "veil").attr("id", "veil")),
            button("Send", |page: &mut Page, _| page.log.push("Send")).disabled(true),
            button("Nothing", |page: &mut Page, _| page.log.push("Nothing")).attr("class", "gone"),
            lens(
                move |input: &mut TextInput| field(input, "Name"),
                |page: &mut Page| &mut page.name,
            ),
            lens(
                move |_: &mut TextInput| text_field_typed(&code).attr("aria-label", "Code"),
                |page: &mut Page| &mut page.code,
            ),
            lens(
                |level: &mut Slider| slider(level),
                |page: &mut Page| &mut page.level,
            ),
            on_expand(
                el::<_, Page, ()>("div", "Harbor")
                    .attr("role", "treeitem")
                    .attr("aria-expanded", page.open.to_string()),
                |page: &mut Page, event: ExpandEvent| page.open = event.expanded,
            ),
            button("Ask", |page: &mut Page, _| page.asks = true),
            page.asks.then(|| {
                let close = button("Close", |page: &mut Page, _| page.asks = false);
                let dialog = el("div", close)
                    .attr("role", "dialog")
                    .attr("aria-label", "Sure?");
                focus_scope(dialog, FocusScope::modal())
            }),
            el("div", (el("div", ()).attr("class", "spacer"), press("Far")))
                .attr("class", "scroller"),
            button("Glider", |page: &mut Page, _| page.log.push("Glider"))
                .attr("style", format!("margin-left: {}px;", page.glides % 50)),
            (page.frames > 12).then(|| press("Late")),
        ),
    ))
}

struct Operated(Rc<RefCell<Option<Outcome>>>);

impl mandrake::Product for Operated {
    type State = Page;
    type Logic = Logic;
    type View = Child;
    const KIND: &'static str = "operate-test";
    const SURFACE: &'static str = "page";
    const LOG_PREFIX: &'static str = "operate-test";

    fn sheet(&self) -> &str {
        SHEET
    }

    fn snapshot(&self, _: &mandrake::Ctx<'_, Self>, _: usize, _: f32) -> ProbeSnapshot {
        ProbeSnapshot::default()
    }

    /// Runs once a frame, so it is what makes things move here.
    fn drain_events(&mut self, ctx: &mut mandrake::Ctx<'_, Self>) -> Vec<String> {
        ctx.runner.update(|page| {
            page.frames += 1;
            page.glides += 1;
        });
        Vec::new()
    }

    fn complete(
        &mut self,
        _: &mut mandrake::Ctx<'_, Self>,
        outcome: &Outcome,
    ) -> Result<(), String> {
        *self.0.borrow_mut() = Some(outcome.clone());
        Ok(())
    }
}

fn run(script: &str, page_at_first: Page) -> (Outcome, Harness<Page, Logic, Child>) {
    let said = Rc::new(RefCell::new(None));
    let scenario = Scenario::parse(script).expect(script);
    let exit = Rc::new(Cell::new(0));
    let product = Operated(said.clone());
    let mut lane = mandrake::Lane::new(product, Some(scenario), None::<PathBuf>, None, exit);
    let hooks: HostHooks<Page, Logic, Child> = HostHooks {
        after_frame: Box::new(move |ctx| lane.after_frame(ctx)),
        ..inert_hooks()
    };
    let init = Init {
        state: page_at_first,
        logic: page as Logic,
        sheet: SHEET.into(),
        fonts: Vec::new(),
        images: Vec::new(),
    };
    let mut host = Harness::with_hooks(init, hooks);
    for _ in 0..600 {
        host.layout_at(300.0, 600.0);
        host.after_frame();
        host.drain_pointer();
        host.after_dispatch();
        if host.close_requested() {
            break;
        }
    }
    let outcome = said
        .borrow_mut()
        .take()
        .expect("the script comes to an end");
    (outcome, host)
}

fn done(script: &str) -> Harness<Page, Logic, Child> {
    let (outcome, host) = run(script, Page::default());
    assert!(outcome.ok, "{script}: {:#?}", outcome.log);
    host
}

/// Runs a script that can't be done. Says why it couldn't, and what it had tried.
fn refusal(script: &str, page: Page) -> (String, Vec<String>) {
    let (outcome, host) = run(&format!("patience 20\n{script}"), page);
    assert!(!outcome.ok, "{script}: {:#?}", outcome.log);
    assert!(host.state().log.is_empty(), "nothing was pressed");
    let (tried, mut said): (Vec<_>, Vec<_>) = outcome
        .log
        .into_iter()
        .partition(|line| line.starts_with("history: "));
    (said.pop().expect("a reason"), tried)
}

#[test]
fn a_page_is_used_by_role_and_name() {
    let host = done(
        r#"
        click button "Save"
        fill textbox "Name" with Ada  Lovelace
        expect textbox "Name" [value="Ada Lovelace"] [focused]
        click button "Far"
        click button "Ask"
        click button "Close" in dialog "Sure?"
        expect no dialog
        click button "Late"
        "#,
    );
    assert_eq!(host.state().log, ["Save", "Far", "Late"]);
    assert_eq!(host.state().name.text(), "Ada  Lovelace");
    assert!(
        host.element_scroll_total() > 0.0,
        "Far was brought into view"
    );
}

#[test]
fn a_request_goes_the_way_of_assistive_technology() {
    let host = done(
        r#"
        request expand treeitem "Harbor"
        expect treeitem [expanded]
        request click treeitem "Harbor"
        expect treeitem [expanded=false]
        request set-value slider with 0.5
        request increment slider
        request set-value textbox "Name" with Grace
        request click button "Buried"
        "#,
    );
    assert_eq!(host.state().level.value, 0.51);
    assert_eq!(host.state().name.text(), "Grace");
    assert_eq!(host.state().log, ["Buried"]);
}

#[test]
fn each_check_fails_for_its_own_reason() {
    let veiled = || Page {
        veil: true,
        ..Page::default()
    };
    let asking = || Page {
        asks: true,
        ..Page::default()
    };
    for (script, page, why) in [
        (
            r#"click button "Sve""#,
            Page::default(),
            "nothing fits; there is button \"Save\"",
        ),
        (
            r#"click button ~"S""#,
            Page::default(),
            "fit: button \"Save\"",
        ),
        (r#"click button "Send""#, Page::default(), "it is disabled"),
        (
            r#"click button "Nothing""#,
            Page::default(),
            "it has no size on the page",
        ),
        (r#"click button "Glider""#, Page::default(), "it is moving"),
        (
            r#"click button "Buried""#,
            veiled(),
            "it is covered by <div id=\"veil\" class=\"veil\">",
        ),
        (r#"click button "Save""#, asking(), "nothing fits"),
        (
            r#"fill textbox "Code" with 7"#,
            Page::default(),
            "it can only be read",
        ),
        (
            r#"fill button "Save" with 7"#,
            Page::default(),
            "it takes no text",
        ),
        ("expect no slider", Page::default(), "is there"),
        (
            r#"expect slider [value="9"]"#,
            Page::default(),
            "nothing fits; there is slider",
        ),
        (
            r#"request expand button "Save""#,
            Page::default(),
            "it doesn't offer that",
        ),
        (
            "request set-value slider with loud",
            Page::default(),
            "it takes a number",
        ),
    ] {
        let (said, _) = refusal(script, page);
        assert!(said.contains(why), "{script}: {said}");
    }
}

#[test]
fn a_script_that_fails_tells_once_what_it_tried_again_and_again() {
    let (_, tried) = refusal(r#"request expand button "Save""#, Page::default());
    let [once] = &tried[..] else {
        panic!("{tried:#?}")
    };
    let start = "history: script: ask for expand on button, stopped, no such action there, ";
    assert!(
        once.starts_with(start) && once.ends_with(" times"),
        "{once}"
    );
}
