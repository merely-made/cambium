use std::cell::{Cell, RefCell};
use std::rc::Rc;

use cambium::{AnyView, GenetCtx, GenetElement, el};
use cambium_genet_winit_host::{
    Contrast, Harness, HostHooks, HostOptions, Init, Motion, PreferenceChoices, Preferences,
    Scheme, inert_hooks,
};
use taproot::Selector;

type Child = Box<dyn AnyView<(), (), GenetCtx, GenetElement>>;
type Logic = fn(&()) -> Child;
type Window = Harness<(), Logic, Child>;

const SHEET: &str = "
    .sign { display: block; width: 100px; height: 10px; }
    .list { height: 60px; overflow-y: auto; }
    @media (prefers-reduced-motion: reduce) { .sign { width: 110px; } }
    @media (prefers-contrast: more) { .sign { height: 20px; } }
    @media (forced-colors: active) { .sign { height: 30px; } }
    @media (prefers-color-scheme: dark) { .sign { margin-left: 5px; } }
";

fn root(_: &()) -> Child {
    let rows = (0..20).map(|_| el("div", "row").attr("style", "height:20px;"));
    let rows: Vec<_> = rows.collect();
    Box::new(el(
        "main",
        (
            el("div", ()).attr("class", "sign"),
            el("div", rows).attr("class", "list"),
        ),
    ))
}

fn open(hooks: HostHooks<(), Logic, Child>, options: HostOptions) -> Window {
    let init = Init {
        state: (),
        logic: root as Logic,
        sheet: SHEET.into(),
        fonts: Vec::new(),
        images: Vec::new(),
    };
    let mut window = Harness::with_hooks_and_options(init, hooks, options);
    window.layout_at(600.0, 300.0);
    window
}

fn plain() -> Window {
    open(inert_hooks(), HostOptions::default())
}

fn rect(window: &Window, class: &str) -> (f32, f32, f32, f32) {
    let found = |dom: &_| taproot::matching_estimated_fixture(dom, &Selector::class(class));
    let node = window.with_dom(|dom| found(dom)[0]);
    window.painted_rect(node).unwrap()
}

/// Left side, width and height.
fn sign(window: &Window) -> (f32, f32, f32) {
    let (left, _, width, height) = rect(window, "sign");
    (left, width, height)
}

fn everything() -> Preferences {
    Preferences {
        motion: Motion::Reduced,
        contrast: Contrast::More,
        scheme: Some(Scheme::Dark),
        text_scale: 1.5,
    }
}

#[test]
fn a_sheet_hears_of_what_the_system_asks_for() {
    let mut window = plain();
    let (left, width, height) = sign(&window);
    assert_eq!((width, height), (100.0, 10.0));

    window.set_system_preferences(Preferences {
        text_scale: 1.0,
        ..everything()
    });
    assert_eq!(sign(&window), (left + 5.0, 110.0, 20.0));

    window.set_system_preferences(Preferences {
        contrast: Contrast::Forced,
        scheme: Some(Scheme::Light),
        ..Preferences::default()
    });
    assert_eq!(sign(&window), (left, 100.0, 30.0));

    window.set_system_preferences(Preferences::default());
    assert_eq!(sign(&window), (left, 100.0, 10.0));
}

#[test]
fn larger_text_enlarges_everything_and_goes_with_the_zoom() {
    let mut window = plain();
    window.set_system_preferences(Preferences {
        text_scale: 1.5,
        ..Preferences::default()
    });
    assert_eq!(window.logical_size(), (400.0, 200.0));
    window.set_ui_zoom(2.0);
    assert_eq!(window.ui_zoom(), 3.0);
    window.step_ui_zoom(false);
    assert_eq!(
        window.ui_zoom(),
        1.75 * 1.5,
        "a step starts from the zoom alone"
    );
}

#[test]
fn what_the_app_has_chosen_goes_over_the_system() {
    let mut window = open(
        inert_hooks(),
        HostOptions {
            preferences: PreferenceChoices {
                motion: Some(Motion::Full),
                text_scale: Some(1.0),
                ..PreferenceChoices::default()
            },
            ..HostOptions::default()
        },
    );
    window.set_system_preferences(everything());
    let kept = Preferences {
        motion: Motion::Full,
        text_scale: 1.0,
        ..everything()
    };
    assert_eq!(window.preferences(), kept);

    window.set_preference_choices(PreferenceChoices::default());
    assert_eq!(window.preferences(), everything());
}

#[test]
fn a_design_that_fits_the_window_keeps_its_size() {
    let options = |text_scale| HostOptions {
        fit_design: Some((600.0, 300.0)),
        preferences: PreferenceChoices {
            text_scale,
            ..PreferenceChoices::default()
        },
        ..HostOptions::default()
    };
    let mut window = open(inert_hooks(), options(None));
    window.set_system_preferences(everything());
    assert_eq!(window.ui_zoom(), 1.0);
    let window = open(inert_hooks(), options(Some(1.25)));
    assert_eq!(window.ui_zoom(), 1.25, "unless the app says otherwise");
}

#[test]
fn a_scrolled_list_stays_where_it_was() {
    let sheet: Rc<RefCell<Option<String>>> = Rc::default();
    let hooks = HostHooks {
        after_dispatch: Box::new({
            let sheet = sheet.clone();
            move |ctx| *ctx.set_sheet = sheet.borrow_mut().take()
        }),
        ..inert_hooks()
    };
    let mut window = open(hooks, HostOptions::default());
    let (left, top, ..) = rect(&window, "list");
    window.wheel_at(left + 5.0, top + 5.0, 0.0, 100.0);
    assert_eq!(window.element_scroll_total(), 100.0);

    window.set_system_preferences(everything());
    assert_eq!(window.element_scroll_total(), 100.0);

    let wide = ".sign { width: 200px; }";
    *sheet.borrow_mut() = Some(format!("{SHEET}{wide}"));
    window.after_dispatch();
    window.relayout();
    assert_eq!(sign(&window).1, 200.0);
    assert_eq!(
        window.element_scroll_total(),
        100.0,
        "nor does a new theme move it"
    );
}

#[test]
fn the_app_is_told_once_and_can_choose() {
    let told: Rc<RefCell<Vec<(Preferences, bool)>>> = Rc::default();
    let choice: Rc<Cell<Option<PreferenceChoices>>> = Rc::default();
    let hooks = HostHooks {
        after_dispatch: Box::new({
            let (told, choice) = (told.clone(), choice.clone());
            move |ctx| {
                let now = (ctx.preferences, ctx.preferences_changed);
                told.borrow_mut().push(now);
                *ctx.set_preferences = choice.take();
            }
        }),
        ..inert_hooks()
    };
    let mut window = open(hooks, HostOptions::default());
    window.after_dispatch();
    window.set_system_preferences(everything());
    window.after_dispatch();
    choice.set(Some(PreferenceChoices {
        scheme: Some(Scheme::Light),
        ..PreferenceChoices::default()
    }));
    window.after_dispatch();
    window.after_dispatch();
    window.after_dispatch();
    let light = Preferences {
        scheme: Some(Scheme::Light),
        ..everything()
    };
    let expected = [
        (Preferences::default(), false),
        (everything(), true),
        (everything(), false),
        (light, true),
        (light, false),
    ];
    assert_eq!(*told.borrow(), expected);
}

#[test]
fn the_app_can_say_what_the_system_has_and_it_has_not() {
    let told: Rc<Cell<Option<(Motion, Motion)>>> = Rc::default();
    let hooks = HostHooks {
        after_dispatch: Box::new({
            let told = told.clone();
            move |ctx| {
                let motions = (ctx.system_preferences.motion, ctx.preferences.motion);
                told.set(ctx.preferences_changed.then_some(motions));
            }
        }),
        ..inert_hooks()
    };
    let choices = PreferenceChoices {
        motion: Some(Motion::Full),
        ..PreferenceChoices::default()
    };
    let options = HostOptions {
        preferences: choices,
        ..HostOptions::default()
    };
    let mut window = open(hooks, options);
    let calm = Preferences {
        motion: Motion::Reduced,
        ..Preferences::default()
    };
    window.set_system_preferences(calm);
    window.after_dispatch();
    assert_eq!(told.take(), Some((Motion::Reduced, Motion::Full)));
    window.after_dispatch();
    assert_eq!(told.take(), None);
}

#[test]
fn every_hook_is_told_whichever_comes_first() {
    let told: Rc<RefCell<Vec<&str>>> = Rc::default();
    let teller = |name| {
        let told = told.clone();
        move |changed: bool| told.borrow_mut().extend(changed.then_some(name))
    };
    let (wake, dispatch) = (teller("wake"), teller("dispatch"));
    let (frame, shown) = (teller("frame"), teller("shown"));
    let hooks = HostHooks {
        after_wake: Box::new(move |ctx| wake(ctx.preferences_changed)),
        after_dispatch: Box::new(move |ctx| dispatch(ctx.preferences_changed)),
        frame: Box::new(move |ctx| {
            frame(ctx.preferences_changed);
            false
        }),
        after_frame: Box::new(move |ctx| shown(ctx.preferences_changed)),
        ..inert_hooks()
    };
    let mut window = open(hooks, HostOptions::default());
    window.set_system_preferences(everything());
    for _ in 0..2 {
        window.wake().wake();
        window.process_wake();
        window.after_dispatch();
        window.prepare_frame();
        window.after_frame();
    }
    assert_eq!(*told.borrow(), ["wake", "dispatch", "frame", "shown"]);
}
