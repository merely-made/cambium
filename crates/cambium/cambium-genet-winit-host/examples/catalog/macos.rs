//! The catalog on macOS, operated through what its window answers to NSAccessibility. This runs in
//! the catalog's own process, because another one needs a permission that only a person can give.
use std::time::{Duration, Instant};

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityElement, NSApplication, NSObjectNSAccessibility as _,
};
use objc2_foundation::{NSArray, NSNumber, NSString};

use cambium_genet_winit_host::{HostHooks, HostWake};

use crate::component_catalog::{CatalogLogic, CatalogState, CatalogView};

enum Step {
    Act(fn()),
    Check(&'static str, fn() -> bool),
}
use Step::{Act, Check};

const STEPS: &[Step] = &[
    Check("a closed disclosure keeps its content", || {
        !shows("Controlled detail content")
    }),
    Act(|| press("AXButton", "Node details")),
    Check("a press opens it", || shows("Controlled detail content")),
    Act(|| press("AXButton", "Node details")),
    Check("and another closes it", || {
        !shows("Controlled detail content")
    }),
    Check("a select box says what is chosen", || {
        text("AXPopUpButton", "Rendering mode") == "Balanced"
    }),
    Act(|| press("AXPopUpButton", "Rendering mode")),
    Check("a press opens its list", || {
        find("AXStaticText", "Detailed").is_some()
    }),
    Act(|| press("AXStaticText", "Detailed")),
    Check("a press picks another", || {
        text("AXPopUpButton", "Rendering mode") == "Detailed"
    }),
    Check("and closes the list", || {
        find("AXStaticText", "Detailed").is_none()
    }),
    Act(|| write("Single line", "graphshell")),
    Check("text reaches a field", || {
        text("AXTextField", "Single line") == "graphshell"
    }),
    Act(|| {
        found("AXSlider", "Zoom").accessibilityPerformIncrement();
    }),
    Check("a slider goes on by a step", || {
        text("AXSlider", "Zoom") == "40%"
    }),
    Act(|| press("AXButton", "Rename the note")),
    Check("a dialog opens", || {
        find("AXWindow", "A new name").is_some_and(|dialog| dialog.isAccessibilityModal())
    }),
    Check("with the focus in its field", || {
        has_focus("AXTextField", "Name of the note")
    }),
    Check("what is behind it is not there", || {
        find("AXSlider", "Zoom").is_none()
    }),
    Act(|| write("Name of the note", "Lichen")),
    Act(|| press("AXButton", "Rename")),
    Check("its button closes it", || {
        find("AXWindow", "A new name").is_none()
    }),
    Check("and the focus goes back", || {
        has_focus("AXButton", "Rename the note")
    }),
    Act(|| press("AXCheckBox", "Wrap lines")),
    Check("a press checks a box", || {
        number("AXCheckBox", "Wrap lines") == 1.0
    }),
    Act(|| press("AXRadioButton", "Links")),
    Check("and shows another tab", || {
        number("AXRadioButton", "Links") == 1.0
    }),
];

/// Has the window work through the steps once it shows its first frame.
pub fn operate(hooks: &mut HostHooks<CatalogState, CatalogLogic, CatalogView>) {
    let mut wakes = false;
    hooks.after_frame = Box::new(move |ctx| {
        if !std::mem::replace(&mut wakes, true) {
            keep_waking(ctx.wake.clone());
        }
    });
    let mut receipt = Receipt::default();
    hooks.after_wake = Box::new(move |_| receipt.go_on());
}

fn keep_waking(wake: HostWake) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(50));
            wake.wake();
        }
    });
}

/// How far the steps have come. They go on each time that the window wakes.
#[derive(Default)]
struct Receipt {
    at: usize,
    since: Option<Instant>,
    failed: usize,
}

impl Receipt {
    fn go_on(&mut self) {
        if self.since.is_none() && !shows("Node details") {
            return;
        }
        let since = *self.since.get_or_insert_with(Instant::now);
        match STEPS.get(self.at) {
            Some(Act(act)) => act(),
            Some(Check(name, holds)) => {
                let holds = holds();
                if !holds && since.elapsed() < Duration::from_secs(5) {
                    return;
                }
                println!("{} {name}", if holds { "ok  " } else { "FAIL" });
                self.failed += usize::from(!holds);
            },
            None => {
                let checks = STEPS.iter().filter(|step| matches!(step, Check(..)));
                let checks = checks.count();
                println!("{} of {checks} passed", checks - self.failed);
                std::process::exit(i32::from(self.failed > 0));
            },
        }
        self.at += 1;
        self.since = Some(Instant::now());
    }
}

type Part = Retained<NSAccessibilityElement>;

fn app() -> Retained<NSApplication> {
    let main = MainThreadMarker::new().expect("hooks run on the main thread");
    NSApplication::sharedApplication(main)
}

fn parts() -> Vec<Part> {
    let windows = app().windows();
    let mut left: Vec<_> = windows
        .iter()
        .filter_map(|window| window.contentView())
        .flat_map(|view| children(view.accessibilityChildren()))
        .collect();
    let mut parts = Vec::new();
    while let Some(part) = left.pop() {
        left.extend(children(part.accessibilityChildren()));
        parts.push(part);
    }
    parts
}

fn children(of: Option<Retained<NSArray>>) -> Vec<Part> {
    let all = of.map(|all| all.to_vec()).unwrap_or_default();
    let parts = all.into_iter().map(|part| part.downcast().ok());
    parts.flatten().collect()
}

fn said(part: &Part) -> Option<String> {
    let title = part.accessibilityTitle().map(|title| title.to_string());
    title.or_else(|| {
        let value = part.accessibilityValue()?;
        Some(value.downcast_ref::<NSString>()?.to_string())
    })
}

fn shows(name: &str) -> bool {
    parts()
        .iter()
        .any(|part| said(part).as_deref() == Some(name))
}

fn is(part: &Part, role: &str, name: &str) -> bool {
    let is = part.accessibilityRole();
    is.is_some_and(|is| is.to_string() == role) && said(part).as_deref() == Some(name)
}

fn find(role: &str, name: &str) -> Option<Part> {
    parts().into_iter().find(|part| is(part, role, name))
}

fn found(role: &str, name: &str) -> Part {
    find(role, name).unwrap_or_else(|| panic!("no {role} is called {name}"))
}

fn press(role: &str, name: &str) {
    found(role, name).accessibilityPerformPress();
}

fn write(field: &str, text: &str) {
    let text = NSString::from_str(text);
    // SAFETY: the value of a text field is a string.
    unsafe { found("AXTextField", field).setAccessibilityValue(Some(&text)) };
}

fn text(role: &str, name: &str) -> String {
    let value = found(role, name).accessibilityValue();
    let text = value.and_then(|value| Some(value.downcast_ref::<NSString>()?.to_string()));
    text.unwrap_or_default()
}

fn number(role: &str, name: &str) -> f64 {
    let value = found(role, name).accessibilityValue();
    let number = value.and_then(|value| Some(value.downcast_ref::<NSNumber>()?.doubleValue()));
    number.unwrap_or(f64::NAN)
}

/// Asks the app where the focus is, as a screen reader does.
fn has_focus(role: &str, name: &str) -> bool {
    let focused = app().accessibilityFocusedUIElement();
    let part: Option<Part> = focused.and_then(|part| part.downcast().ok());
    part.is_some_and(|part| is(&part, role, name) && part.isAccessibilityFocused())
}
