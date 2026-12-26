//! A password that a script types is in nothing its run writes down.
use super::*;
use cambium::{AnyView, FieldSpec, GenetCtx, GenetElement, MASK, TextInput, form_field};
use cambium_rootstock::{Hook, Host, HostHooks, HostOptions, HostState, HostWake, Runner};
use genet_scripted_dom::ScriptedDom;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

type V = Box<dyn AnyView<TextInput, (), GenetCtx, GenetElement>>;
type Logic = fn(&TextInput) -> V;

fn view(password: &TextInput) -> V {
    Box::new(form_field(password, &FieldSpec::new("Password")))
}

struct SigningIn;
impl Product for SigningIn {
    type State = TextInput;
    type Logic = Logic;
    type View = V;
    const KIND: &'static str = "secret-test";
    const SURFACE: &'static str = "local";
    const LOG_PREFIX: &'static str = "secret-test";

    fn sheet(&self) -> &str {
        ""
    }

    /// A product that tells all it can read of the field.
    fn snapshot(&self, ctx: &Ctx<'_, Self>, _: usize, _: f32) -> ProbeSnapshot {
        let field = ctx.runner.state();
        ProbeSnapshot::default()
            .with_field("field", format!("{field:?}"))
            .with_field("shown", field.shown_text())
    }
}

#[test]
fn a_typed_password_is_in_no_receipt() {
    for script_files in [false, true] {
        let path = std::env::temp_dir().join(format!(
            "mandrake-secret-{}-{script_files}.receipt",
            std::process::id()
        ));
        let exit_code = Rc::new(Cell::new(0));
        let mut lane = Lane::new(SigningIn, None, Some(path.clone()), None, exit_code);
        if script_files {
            let config = crate::LaneConfig {
                scenario: "unused.scn".into(),
                capture_dir: None,
                receipt: Some(path.clone()),
            };
            lane.script_files = Some(crate::scenario::ScriptFiles::new(config, |_| None));
        }
        let lane = Rc::new(RefCell::new(lane));
        let mut password = TextInput::default();
        password.set_secret(true);
        let mut state: HostState<TextInput, Logic, V> = HostState::new();
        let dom = Rc::new(RefCell::new(ScriptedDom::new()));
        state.runner = Some(Runner::new(dom, view as Logic, password));
        let wake = HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
        let mut hooks = HostHooks::inert();
        let driving = lane.clone();
        hooks.after_frame = Box::new(move |ctx| {
            let mut lane = driving.borrow_mut();
            let steps = [
                "key Tab",
                "input-text hunter2",
                "key Ctrl+c",
                "remember typed",
                "differs typed shown field",
                "clipboard-is anything",
            ];
            for step in steps {
                let mut probe = Probe {
                    ctx,
                    lane: &mut lane,
                };
                if let Err(error) = probe.app_step(step) {
                    lane.errors.push(error);
                }
            }
            lane.request_close();
            lane.after_frame(ctx);
        });
        let mut host = Host::new(HostOptions::default(), None, hooks, state, wake);
        host.relayout(200.0, 200.0);
        host.with_ctx(Hook::AfterFrame);
        assert_eq!(host.s.runner.as_ref().unwrap().state().text(), "hunter2");
        let written = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert!(written.contains(&MASK.to_string().repeat(7)), "{written}");
        assert!(!written.contains("hunter2"), "{written}");
        // This run fails, so it tells what was last done.
        let typed = "history: script: type in secret on textbox";
        assert!(written.contains(typed), "{written}");
    }
}
