use cambium::Clipboard as _;
use cambium_rootstock::{HostPointer, WindowCommand};
use taproot::{
    Automatable, AutomatableExt, Control, Driveable, Hit, ProbeSnapshot, ProbeSurface, Selector,
    SelectorTarget, SemanticNode, SemanticRequest, Standing,
};

use crate::{Checkpoints, Ctx, Lane, Product, operate, pixels};

#[cfg(test)]
#[path = "dialog_tests.rs"]
mod dialog_tests;
#[cfg(test)]
#[path = "probe_tests.rs"]
mod owner_tests;
#[cfg(test)]
#[path = "secret_tests.rs"]
mod secret_tests;

pub(crate) struct Probe<'a, 'c, P: Product> {
    pub(crate) ctx: &'a mut Ctx<'c, P>,
    pub(crate) lane: &'a mut Lane<P>,
}

impl<P: Product> Automatable for Probe<'_, '_, P> {
    fn with_surfaces<R>(&self, f: impl FnOnce(&[ProbeSurface<'_>]) -> R) -> R {
        let dom = self.ctx.runner.dom();
        let dom = dom.borrow();
        let (width, height) = self.ctx.logical_size;
        f(&[ProbeSurface {
            name: P::SURFACE,
            dom: &dom,
            rect: [0.0, 0.0, width, height],
            sheet: self.lane.product.sheet(),
        }])
    }

    fn selector_target(&self, selector: &Selector) -> SelectorTarget {
        let Some(projection) = self.ctx.semantic_projection() else {
            return SelectorTarget::Miss;
        };
        let envelopes = matches!(selector.matcher, taproot::Match::Key(_))
            .then(|| self.ctx.semantic_envelopes(&projection).ok())
            .flatten();
        let key = |id| envelopes.as_ref()?.authored_key(id);
        let lookup = taproot::AccessKitLookup::new(&projection.tree, |id| projection.dom_node(id))
            .with_authored_keys(&key);
        let nodes = taproot::matching_prefer_exact_with_lookup(
            &self.ctx.runner.dom().borrow(),
            selector,
            &lookup,
        );
        if matches!(selector.matcher, taproot::Match::Key(_)) && nodes.len() != 1 {
            return SelectorTarget::Miss;
        }
        for target in nodes {
            let taproot::SemanticTarget::Dom(owner) = target else {
                return SelectorTarget::Miss;
            };
            let behind = self.ctx.runner.unavailable(owner) == Some(cambium::Unavailable::Behind);
            let placement = self.ctx.painted_rect(owner).filter(|_| !behind);
            let placement = placement.map(|r| (owner, r));
            if let Some((owner, (x, y, width, height))) = placement
                && [x, y, width, height].iter().all(|v| v.is_finite())
                && width > 0.0
                && height > 0.0
            {
                return SelectorTarget::Hit(Hit {
                    surface: P::SURFACE,
                    point: self
                        .lane
                        .product
                        .target_point(self.ctx, owner, [x, y, width, height]),
                });
            }
        }
        SelectorTarget::Miss
    }

    fn snapshot(&self) -> ProbeSnapshot {
        let snapshot =
            self.lane
                .product
                .snapshot(self.ctx, self.lane.captures.len(), self.lane.opacity);
        if self.lane.script_files.is_some() {
            snapshot.with_field("captures", self.lane.captures.len().to_string())
        } else {
            snapshot
        }
    }

    fn click_target(&mut self, selector: &Selector) -> Option<bool> {
        let accepted = self
            .lane
            .clicks
            .click(self.ctx, selector, |ctx, node, rect| {
                self.lane.product.target_point(ctx, node, rect)
            });
        if !accepted {
            let modal = self.ctx.runner.modal_scope();
            let open = modal.map_or("", |_| " while a dialog is open");
            self.lane
                .misses
                .borrow_mut()
                .push(format!("selector click refused for {selector:?}{open}"));
        }
        Some(accepted)
    }

    fn drain_events(&mut self) -> Vec<String> {
        self.lane.product.drain_events(self.ctx)
    }

    fn act(&mut self, label: &str) -> bool {
        self.lane.product.act(self.ctx, label)
    }

    fn act_id(&mut self, id: &str) -> bool {
        self.lane.clicks.act_id(self.ctx, id)
    }

    fn press(&mut self, x: f32, y: f32) {
        self.ctx.pointer.push(HostPointer::Press(x, y));
    }

    fn moved(&mut self, x: f32, y: f32) {
        self.ctx.pointer.push(HostPointer::Moved(x, y));
    }

    fn release(&mut self, x: f32, y: f32) {
        self.ctx.pointer.push(HostPointer::Release(x, y));
    }

    fn read_published<R>(
        &self,
        surface: &str,
        read: impl FnOnce(&[SemanticNode<'_>]) -> R,
    ) -> Option<R> {
        (surface == P::SURFACE).then(|| operate::read_published::<P, _>(self.ctx, read))?
    }

    fn standing(&self, control: &Control) -> Standing {
        operate::standing(self.ctx, &self.lane.product, control.target)
    }

    fn bring_into_view(&mut self, control: &Control) {
        operate::bring_into_view::<P>(self.ctx, control.target);
    }

    fn type_over(&mut self, text: &str) -> Result<(), String> {
        operate::type_over::<P>(self.ctx, text);
        Ok(())
    }

    fn request(&mut self, control: &Control, request: &SemanticRequest) -> Result<(), String> {
        let asked = operate::request::<P>(self.ctx, control, request)?;
        self.lane.asked = Some(asked);
        Ok(())
    }

    fn answer(&mut self) -> Option<Result<(), String>> {
        let answer = self.lane.asked.as_ref()?.result()?;
        self.lane.asked = None;
        Some(operate::in_words(answer))
    }

    fn busy(&mut self) -> Option<bool> {
        let pending = self.lane.capture_pending();
        self.lane.product.busy_mut(self.ctx, pending)
    }
}

impl<P: Product> Driveable for Probe<'_, '_, P> {
    fn capture(&mut self, name: &str) -> bool {
        let path = self.lane.named_capture(name);
        match self.lane.arm_capture(self.ctx, name.to_owned(), path) {
            Ok(()) => {
                self.lane.conformance.survey::<P>(self.ctx, name);
                true
            },
            Err(why) => {
                self.lane.errors.push(why);
                false
            },
        }
    }

    fn app_step(&mut self, line: &str) -> Result<(), String> {
        if let Some(invocation) = crate::command::parse(line) {
            let invocation = invocation?;
            let outcome = self.lane.product.invoke(self.ctx, &invocation);
            self.lane
                .commands
                .get_or_insert_with(Default::default)
                .record(&invocation, outcome.as_ref());
            return crate::command::step_result(outcome.as_ref());
        }
        if let Some(argument) = line.strip_prefix("file ")
            && let Some(files) = &mut self.lane.script_files
        {
            return files.answer(argument.trim());
        }
        if let Some(events) = input_text_events(line) {
            for event in events {
                self.ctx.press_key(event);
            }
            return Ok(());
        }
        if let Some((verb, text)) = line.split_once(' ')
            && let "clipboard" | "clipboard-is" = verb
        {
            let clipboard = self.ctx.clipboard.as_mut().ok_or("no clipboard")?;
            if verb == "clipboard" {
                return clipboard.write_text(text).map_err(|why| why.to_string());
            }
            let held = clipboard.read_text().map_err(|why| why.to_string())?;
            return (held == text)
                .then_some(())
                .ok_or_else(|| "the clipboard holds another text".to_owned());
        }
        if let Some(done) = crate::conform::step(self, line) {
            return done;
        }
        let words: Vec<_> = line.split_whitespace().collect();
        match words.as_slice() {
            ["cost-begin", name] => self.lane.costs.begin(name)?,
            ["cost-end"] => self.lane.costs.end()?,
            ["key", name] => {
                let event =
                    scenario_key(name).ok_or_else(|| format!("unsupported scenario key {name}"))?;
                self.ctx.press_key(event);
            },
            ["wheel", ..] => {
                let step = crate::wheel::parse(line)?;
                let (x, y) = match &step.at {
                    crate::wheel::WheelAt::Point(x, y) => (*x, *y),
                    crate::wheel::WheelAt::Selector(selector) => {
                        self.resolve(selector)
                            .ok_or_else(|| format!("no current pointer target for {selector:?}"))?
                            .point
                    },
                };
                self.ctx.pointer.push(step.at_point(x, y));
            },
            ["resize", width, height] => {
                let dimension = |value: &str| {
                    value
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite() && *v >= 1.0 && *v <= 16_384.0)
                        .ok_or_else(|| format!("invalid native size {value}"))
                };
                self.ctx
                    .window_commands
                    .push(WindowCommand::Resize(dimension(width)?, dimension(height)?));
            },
            ["remember", name] => {
                let fields = self.snapshot().fields;
                self.lane.checkpoints.insert((*name).into(), fields);
            },
            ["zoom", value] => {
                let zoom = value
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite() && (0.5..=2.0).contains(v))
                    .ok_or_else(|| format!("invalid receipt zoom {value}"))?;
                *self.ctx.set_ui_zoom = Some(zoom);
            },
            ["opacity", value] => {
                let opacity = value
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite() && (0.0..=1.0).contains(v))
                    .ok_or_else(|| format!("invalid receipt opacity {value}"))?;
                self.lane.opacity = opacity;
                if let Some(sheet) = self.lane.product.opacity_sheet(opacity) {
                    *self.ctx.set_sheet = Some(sheet);
                }
            },
            [
                verb @ ("body-pixels-change" | "viewport-pixels-change" | "viewport-pixels-same"),
                first,
                second,
            ] => {
                let check = pixels::compare(&self.lane.captures, verb, first, second)?;
                self.lane.pixel_checks.push(check);
            },
            [
                verb @ ("same" | "differs" | "more" | "dropped"),
                name,
                fields @ ..,
            ] if !fields.is_empty() => {
                let now = self.snapshot();
                Checkpoints(&self.lane.checkpoints).compare(verb, name, fields, &now)?;
            },
            [
                verb @ ("captures-differ" | "capture-size-changed"),
                first,
                second,
            ] => {
                let capture = |name: &str| {
                    self.lane
                        .captures
                        .iter()
                        .find(|c| c.name == name)
                        .ok_or_else(|| format!("capture {name} has not completed"))
                };
                let (a, b) = (capture(first)?, capture(second)?);
                let changed = if *verb == "captures-differ" {
                    a.digest != b.digest
                } else {
                    (a.width, a.height) != (b.width, b.height)
                };
                if !changed {
                    return Err(format!("{verb}: {first} and {second} agree"));
                }
            },
            _ => {
                let Lane {
                    product,
                    checkpoints,
                    clicks,
                    ..
                } = &mut *self.lane;
                return product.app_step_with_clicks(
                    self.ctx,
                    Checkpoints(checkpoints),
                    clicks,
                    line,
                );
            },
        }
        Ok(())
    }
}

/// A key by its name or character, after any of `Ctrl+`, `Shift+`, `Alt+` and `Meta+`.
fn scenario_key(name: &str) -> Option<cambium::KeyEvent> {
    use cambium::{Key, KeyEvent, Modifiers, NamedKey};
    let mut mods = Modifiers::default();
    let mut base = name;
    while let Some((modifier, rest)) = base.split_once('+').filter(|(_, rest)| !rest.is_empty()) {
        match modifier {
            "Ctrl" => mods.ctrl = true,
            "Shift" => mods.shift = true,
            "Alt" => mods.alt = true,
            "Meta" => mods.meta = true,
            _ => return None,
        }
        base = rest;
    }
    let key = match NamedKey::from_name(base) {
        Some(named) => Key::Named(named),
        None if base.chars().count() == 1 => Key::Character(base.into()),
        None => return None,
    };
    Some(KeyEvent::with_mods(key, mods))
}

fn input_text_events(line: &str) -> Option<[cambium::KeyEvent; 2]> {
    let mut rest = line.strip_prefix("input-text")?.chars();
    if !rest.next()?.is_whitespace() {
        return None;
    }
    let mut select = cambium::KeyEvent::new(cambium::Key::Character("a".into()));
    select.mods.ctrl = true;
    Some([
        select,
        cambium::KeyEvent::new(cambium::Key::Character(rest.as_str().into())),
    ])
}

#[cfg(test)]
mod tests {
    #[test]
    fn input_text_preserves_multiword_titles_and_json_payloads() {
        use cambium::Key;
        for value in [
            "A graph title",
            r#"{"title": "two words", "notes": "a  b"}"#,
            "trailing  ",
        ] {
            let line = format!("input-text {value}");
            let [select, text] = super::input_text_events(&line).expect("shared input verb");
            assert!(matches!(select.key, Key::Character(ref text) if text == "a"));
            assert!(select.mods.ctrl);
            assert!(matches!(text.key, Key::Character(ref text) if text == value));
            assert_eq!(text.mods, cambium::Modifiers::default());
        }
        assert!(super::input_text_events("input-textual title").is_none());
        assert!(super::input_text_events("key Enter").is_none());
    }

    #[test]
    fn a_key_takes_any_modifiers_and_may_be_a_plus() {
        use cambium::{Key, NamedKey};
        let paste = super::scenario_key("Ctrl+Shift+v").expect("a chord");
        assert!(matches!(paste.key, Key::Character(ref letter) if letter == "v"));
        assert!(paste.mods.ctrl && paste.mods.shift && !paste.mods.alt && !paste.mods.meta);
        for named in NamedKey::ALL {
            let key = super::scenario_key(&format!("{named:?}")).expect("every key has a name");
            assert!(matches!(key.key, Key::Named(key) if key == *named));
        }
        let back = super::scenario_key("Shift+Tab").expect("a named key");
        assert!(matches!(back.key, Key::Named(NamedKey::Tab)) && back.mods.shift);
        for name in ["+", "Ctrl++"] {
            let plus = super::scenario_key(name).expect("a plus");
            assert!(matches!(plus.key, Key::Character(ref sign) if sign == "+"));
        }
        assert!(super::scenario_key("Hyper+a").is_none());
        assert!(super::scenario_key("Tabulator").is_none());
    }
}

#[cfg(test)]
mod text_tests {
    use super::*;
    use cambium::{AnyView, GenetCtx, GenetElement, TextInput, text_field_typed};
    use cambium_rootstock::{
        Hook, Host, HostHooks, HostOptions, HostState, HostWake, HostWindow, Runner,
    };
    use genet_scripted_dom::ScriptedDom;
    use std::{
        cell::{Cell, RefCell},
        path::PathBuf,
        rc::Rc,
        sync::Arc,
    };
    type View = Box<dyn AnyView<TextInput, (), GenetCtx, GenetElement>>;
    type Logic = fn(&TextInput) -> View;
    fn view(state: &TextInput) -> View {
        Box::new(text_field_typed(state).attr("role", "textbox"))
    }
    struct TextProduct;
    impl Product for TextProduct {
        type State = TextInput;
        type Logic = Logic;
        type View = View;
        const KIND: &'static str = "text-test";
        const SURFACE: &'static str = "text-test";
        const LOG_PREFIX: &'static str = "text-test";
        fn sheet(&self) -> &str {
            ""
        }
        fn snapshot(&self, _: &Ctx<'_, Self>, _: usize, _: f32) -> ProbeSnapshot {
            ProbeSnapshot::default()
        }
        fn drain_events(&mut self, _: &mut Ctx<'_, Self>) -> Vec<String> {
            vec![]
        }
        fn default_capture_path(&self) -> PathBuf {
            PathBuf::new()
        }
    }
    struct Window;
    impl HostWindow for Window {
        fn request_redraw(&self) {}
        fn inner_size(&self) -> (u32, u32) {
            (100, 100)
        }
        fn scale_factor(&self) -> f64 {
            1.0
        }
        fn set_text_input(&self, _: Option<cambium_rootstock::TextPurpose>) {}
        fn set_ime_cursor_area(&self, _: f64, _: f64, _: f64, _: f64) {}
    }
    #[test]
    fn scenario_text_replaces_the_control_value_with_the_complete_payload() {
        let mut state = HostState::new();
        state.window = Some(Box::new(Window));
        let mut runner = Runner::new(
            Rc::new(RefCell::new(ScriptedDom::new())),
            view as Logic,
            TextInput::new("previous"),
        );
        let node = taproot::matching_estimated_fixture(
            &*runner.dom().borrow(),
            &Selector::role("textbox"),
        )[0];
        runner.set_focus(Some(node));
        state.runner = Some(runner);
        let wake = HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
        let hooks = HostHooks {
            after_dispatch: Box::new(|ctx| {
                let mut lane = Lane::new(TextProduct, None, None, None, Rc::new(Cell::new(0)));
                let mut probe = Probe {
                    ctx,
                    lane: &mut lane,
                };
                for payload in [
                    "IBM Plex Mono",
                    "Source Serif 4",
                    "p { font-family: serif; }",
                    "α  β",
                ] {
                    probe.app_step(&format!("input-text {payload}")).unwrap();
                    assert_eq!(probe.ctx.runner.state().text(), payload);
                }
            }),
            ..HostHooks::inert()
        };
        let mut host = Host::new(HostOptions::default(), None, hooks, state, wake);
        host.with_ctx(Hook::AfterDispatch);
    }
}
