//! In a group of drawn buttons the primary look goes along with the focus.
use std::cell::RefCell;

use cambium::{
    ButtonKind, GenetCtx, GenetElement, SHAPED_BUTTON_CSS, button_group, custom_leaf_key, el,
    shaped_button,
};
use cambium_genet_winit_host::{Harness, Motion as SystemMotion, Preferences};
use genet_scripted_dom::NodeId;
use layout_dom_api::LayoutDom;
use sprigging::{ButtonFill, ButtonPaint, ButtonShapeLeaf};
use tabard::theme::registry::{Mode, THEME_ID_MERELY, ThemeRegistry};
use tabard::{ButtonLook, Density, Motion, NamedLook};
use winit::keyboard::NamedKey;

type App = RefCell<Vec<&'static str>>;
type Child = Box<dyn cambium::AnyView<App, (), GenetCtx, GenetElement>>;
type Page = Harness<App, fn(&App) -> Child, Child>;

const NAMES: [&str; 3] = ["Open", "Copy address", "Save note"];
const SAVE: usize = 2;

fn page(_: &App) -> Child {
    let buttons = NAMES.map(|name| {
        let kind = match name {
            "Save note" => ButtonKind::Primary,
            _ => ButtonKind::Ordinary,
        };
        Box::new(shaped_button(kind, name, move |app: &mut App, _| {
            app.borrow_mut().push(name);
        })) as Child
    });
    let group = button_group("Address", buttons.into_iter().collect::<Vec<_>>());
    let main = el("main", el("div", group).attr("class", "row"));
    Box::new(main.attr("lang", "en"))
}

fn open(look: ButtonLook, mode: &Mode, motion: Motion, density: Density) -> Page {
    let registry = ThemeRegistry::default();
    let mut theme = registry.theme_def(THEME_ID_MERELY).unwrap().clone();
    theme.buttons = look;
    theme.measures.density = density;
    theme.measures.motion = motion;
    let sheet = format!(
        "{}\n{SHAPED_BUTTON_CSS}\n\
         main {{ width:560px; height:140px; background:var(--tabard-color-surface); \
         color:var(--tabard-color-text); font:13px sans-serif; }}\n.row {{ padding:40px; }}",
        theme.css_custom_properties_for_mode(mode).unwrap()
    );
    let mut page = Page::new(sheet, App::default(), page as fn(&App) -> Child);
    page.set_press_clock(0.0);
    page.layout_at(560.0, 140.0);
    page
}

fn plain(look: ButtonLook) -> Page {
    open(look, &Mode::Light, Motion::Full, Density::Regular)
}

fn button(page: &Page, at: usize) -> NodeId {
    page.with_dom(|dom| dom.all_with_class(dom.document(), "shaped-button")[at])
}

fn shown(page: &mut Page, at: usize) -> ButtonPaint {
    let key = page.with_dom(|dom| {
        custom_leaf_key(
            dom,
            dom.all_with_class(dom.document(), "shaped-button-shape")[at],
        )
    });
    let leaf = page.leaves().get_mut_as::<ButtonShapeLeaf>(&key.unwrap());
    *leaf.expect("the host made the leaf").shown()
}

fn colors(page: &Page) -> Vec<String> {
    let color = |at| page.computed_value(button(page, at), "color").unwrap();
    (0..NAMES.len()).map(color).collect()
}

/// The buttons that have settled on a solid look, with labels to match.
fn solid(page: &mut Page) -> Vec<usize> {
    let solid: Vec<_> = (0..NAMES.len())
        .filter(|at| {
            let shown = shown(page, *at);
            assert_eq!(shown.towards, None, "button {at} has settled");
            shown.form.fill == ButtonFill::Solid
        })
        .collect();
    let colors = colors(page);
    for at in 0..NAMES.len() {
        for other in 0..NAMES.len() {
            let alike = solid.contains(&at) == solid.contains(&other);
            assert_eq!(colors[at] == colors[other], alike, "{colors:?}");
        }
    }
    solid
}

#[test]
fn the_solid_button_is_the_one_that_enter_presses() {
    for look in NamedLook::ALL {
        let mut page = plain(look.look());
        assert_eq!(solid(&mut page), [SAVE], "{look:?} at rest");
        let mut now = 0.0;
        page.tab(true);
        for (key, at) in [
            (None, 0),
            (Some(NamedKey::ArrowRight), 1),
            (Some(NamedKey::ArrowRight), 2),
            (Some(NamedKey::ArrowRight), 0),
            (Some(NamedKey::ArrowLeft), 2),
        ] {
            if let Some(key) = key {
                page.key_named(key);
            }
            page.relayout();
            now += 1000.0;
            page.set_press_clock(now);
            assert_eq!(solid(&mut page), [at], "{look:?}");
            assert!(shown(&mut page, at).state.shows_focus);
            page.key_named(NamedKey::Enter);
            assert_eq!(page.state().borrow_mut().pop(), Some(NAMES[at]));
        }

        page.set_window_focus(false);
        page.set_press_clock(now + 1000.0);
        assert!(solid(&mut page).is_empty(), "{look:?}: not in use");
        page.set_window_focus(true);
        page.set_press_clock(now + 2000.0);
        assert_eq!(solid(&mut page), [SAVE], "the focus is where it was");

        page.key_named(NamedKey::ArrowRight);
        page.set_press_clock(now + 3000.0);
        assert_eq!(solid(&mut page), [0]);
        page.click_at(550.0, 130.0);
        page.relayout();
        page.set_press_clock(now + 4000.0);
        assert_eq!(page.focus(), None);
        assert_eq!(solid(&mut page), [SAVE], "the focus has left the group");
    }
}

#[test]
fn a_look_travels_and_nothing_else_moves() {
    for look in NamedLook::ALL {
        let mut page = plain(look.look());
        let places = |page: &Page| {
            [0, 1, 2].map(|at| {
                let label = page
                    .with_dom(|dom| dom.all_with_class(dom.document(), "shaped-button-label")[at]);
                (
                    page.painted_rect(button(page, at)),
                    page.painted_rect(label),
                )
            })
        };
        let resting = places(&page);
        let labels = colors(&page);
        page.tab(true);
        page.relayout();
        let mut last = 0.0;
        for now in [30.0, 60.0, 120.0, 200.0] {
            page.set_press_clock(now);
            let (_, going) = shown(&mut page, 0).towards.expect("on its way");
            let (_, leaving) = shown(&mut page, SAVE).towards.expect("on its way");
            assert!(going > last && going < 1.0, "{look:?} at {now}: {going}");
            assert!((going + leaving - 1.0).abs() < 1e-5);
            assert_eq!(shown(&mut page, 1).towards, None);
            let turned = colors(&page) == [labels[2].clone(), labels[1].clone(), labels[0].clone()];
            assert_eq!(turned, going >= 0.5, "{look:?} at {now}");
            assert_eq!(places(&page), resting, "{look:?} at {now}");
            last = going;
        }
        page.set_press_clock(400.0);
        assert_eq!(solid(&mut page), [0]);
        assert_eq!(places(&page), resting);
    }
}

#[test]
fn with_less_motion_the_look_is_there_at_once() {
    for motion in [Motion::Reduced, Motion::None] {
        let look = ButtonLook::default();
        let mut page = open(look, &Mode::Light, motion, Density::Regular);
        page.tab(true);
        page.relayout();
        assert_eq!(solid(&mut page), [0], "{motion:?}");
    }
    let mut page = plain(ButtonLook::default());
    page.set_system_preferences(Preferences {
        motion: SystemMotion::Reduced,
        ..Preferences::default()
    });
    page.tab(true);
    page.relayout();
    assert_eq!(solid(&mut page), [0]);
}

#[test]
fn a_theme_can_leave_the_look_where_it_is() {
    let look = ButtonLook {
        follow_focus: false,
        ..ButtonLook::default()
    };
    let mut page = plain(look);
    page.tab(true);
    page.set_press_clock(1000.0);
    assert_eq!(solid(&mut page), [SAVE]);
    assert!(shown(&mut page, 0).state.shows_focus);
    page.set_window_focus(false);
    page.set_press_clock(2000.0);
    assert_eq!(solid(&mut page), [SAVE]);
}

#[test]
fn a_screen_reader_hears_the_same_whatever_the_look() {
    let heard = |page: &Page| {
        let (tree, _) = page.a11y_tree();
        let nodes = tree.nodes.into_iter().map(|(_, node)| node);
        let told = nodes.map(|node| format!("{:?} {:?} {node:?}", node.role(), node.label()));
        told.collect::<Vec<_>>()
    };
    let mut page = plain(ButtonLook::default());
    let resting = heard(&page);
    assert!(resting.iter().any(|told| told.contains("Address")));
    page.tab(true);
    page.set_press_clock(1000.0);
    assert_eq!(solid(&mut page), [0]);
    assert_eq!(heard(&page), resting);
}

#[test]
fn a_group_conforms_wherever_the_look_is() {
    for look in NamedLook::ALL {
        for mode in [Mode::Light, Mode::Dark] {
            for density in [Density::Compact, Density::Regular] {
                let mut page = open(look.look(), &mode, Motion::Reduced, density);
                for focus in 0..=NAMES.len() {
                    if focus > 0 {
                        page.tab(true);
                        page.relayout();
                    }
                    let report = page.conformance(&[]);
                    let what = format!("{look:?} {mode:?} {density:?} {focus}");
                    assert!(report.findings.is_empty(), "{what}: {report}");
                }
            }
        }
    }
}
