//! A panel whose edge climbs around its selected tab, in a real window without a screen.
use cambium::{
    GenetCtx, GenetElement, Orientation, SHAPED_TABS_CSS, TabBar, TabItem, custom_leaf_key, el,
    shaped_tabs,
};
use cambium_genet_winit_host::Harness;
use cambium_rootstock::conformance::{Excused, Rule, Waiver};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};
use sprigging::{TabsPaint, TabsShapeLeaf};
use tabard::theme::registry::{Mode, THEME_ID_MERELY, ThemeRegistry};
use tabard::{Density, Motion, NamedLook, Strength, TabContour, TabLook};

#[path = "shaped_tabs/moving.rs"]
mod moving;
#[path = "shaped_button/picture.rs"]
mod picture;
#[path = "shaped_tabs/places.rs"]
mod places;
#[path = "shaped_tabs/ring.rs"]
mod ring;

struct App {
    names: Vec<&'static str>,
    selected: usize,
    disabled: Option<usize>,
    closable: bool,
    vertical: bool,
    direction: &'static str,
    closed: Vec<usize>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            names: vec!["Notes", "Sources", "History", "Links"],
            selected: 1,
            disabled: None,
            closable: false,
            vertical: false,
            direction: "ltr",
            closed: Vec::new(),
        }
    }
}

type Child = Box<dyn cambium::AnyView<App, (), GenetCtx, GenetElement>>;
type Page = Harness<App, fn(&App) -> Child, Child>;

fn view(app: &App) -> Child {
    let items: Vec<_> = (app.names.iter().enumerate())
        .map(|(at, name)| TabItem::new(*name).disabled(app.disabled == Some(at)))
        .collect();
    let bar = TabBar::new(&items, app.selected)
        .with_label("Parts")
        .with_orientation(match app.vertical {
            true => Orientation::Vertical,
            false => Orientation::Horizontal,
        });
    let tabs = shaped_tabs(
        bar,
        el::<_, App, ()>("p", app.names.get(app.selected).copied().unwrap_or("None")),
        |app: &mut App, at| app.selected = at,
        (app.closable).then_some(|app: &mut App, at: usize| app.closed.push(at)),
    );
    let main = el::<_, App, ()>("main", tabs).attr("lang", "en");
    Box::new(main.attr("dir", app.direction))
}

struct Setup {
    look: TabLook,
    mode: Mode,
    density: Density,
    motion: Motion,
    width: f32,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            look: TabLook::default(),
            mode: Mode::Light,
            density: Density::Regular,
            motion: Motion::Full,
            width: 500.0,
        }
    }
}

impl Setup {
    fn of(contour: TabContour, strength: u8) -> Self {
        let strength = Strength::new(strength).unwrap();
        Self {
            look: TabLook { contour, strength },
            ..Self::default()
        }
    }

    fn theme(&self) -> tabard::Theme {
        let registry = ThemeRegistry::default();
        let mut theme = registry.theme_def(THEME_ID_MERELY).unwrap().clone();
        theme.buttons.tabs = self.look;
        theme.measures.density = self.density;
        theme.measures.motion = self.motion;
        theme
    }

    fn open(&self, app: App) -> Page {
        open(&self.theme(), &self.mode, "bg", self.width, app)
    }
}

fn open(theme: &tabard::Theme, mode: &Mode, ground: &str, width: f32, app: App) -> Page {
    let sheet = format!(
        "{}\n{SHAPED_TABS_CSS}\n\
         main {{ box-sizing:border-box; width:{width}px; height:200px; padding:20px; \
         background:var(--tabard-color-{ground}); color:var(--tabard-color-text); \
         font:13px sans-serif; }} p {{ margin:0; }}",
        theme.css_custom_properties_for_mode(mode).unwrap()
    );
    let mut page = Page::new(sheet, app, view as fn(&App) -> Child);
    page.set_press_clock(0.0);
    page.layout_at(width, 200.0);
    page
}

fn find(page: &Page, class: &str, at: usize) -> NodeId {
    page.with_dom(|dom| dom.all_with_class(dom.document(), class)[at])
}

fn rect(page: &Page, class: &str, at: usize) -> [f32; 4] {
    let (x, y, width, height) = page.painted_rect(find(page, class, at)).unwrap();
    [x, y, width, height]
}

fn middle(page: &Page, at: usize) -> (f32, f32) {
    let [x, y, width, height] = rect(page, "tab", at);
    (x + width / 2.0, y + height / 2.0)
}

fn attribute(page: &Page, node: NodeId, name: &str) -> Option<String> {
    page.with_dom(|dom| {
        let value = dom.attribute(node, &Namespace::default(), &LocalName::from(name));
        value.map(str::to_owned)
    })
}

fn shape_key(dom: &ScriptedDom) -> Option<u64> {
    let shapes = dom.all_with_class(dom.document(), "shaped-tabs-shape");
    custom_leaf_key(dom, *shapes.first()?)
}

fn shown(page: &mut Page) -> TabsPaint {
    let key = page.with_dom(shape_key).unwrap();
    let leaf = page.leaves().get_mut_as::<TabsShapeLeaf>(&key);
    leaf.expect("the host made the leaf").shown().clone()
}

/// The sides of a tab, as they are in the panel's own box.
fn span(page: &Page, at: usize) -> [f32; 2] {
    let ([x, _, width, _], [left, ..]) = (rect(page, "tab", at), rect(page, "shaped-tabs", 0));
    [x - left + 2.0, x - left + width - 2.0]
}

fn near(one: [f32; 2], other: [f32; 2]) -> bool {
    (one[0] - other[0]).abs() < 0.05 && (one[1] - other[1]).abs() < 0.05
}

#[test]
fn a_theme_sets_the_contour_and_without_one_it_is_uneven_facets() {
    for contour in TabContour::ALL {
        let known = sprigging::TabContour::from_name(contour.key());
        assert!(known.is_some(), "{}", contour.key());
    }
    for (look, contour, strength) in [
        (NamedLook::Facets, sprigging::TabContour::Uneven, 0.55),
        (NamedLook::Braces, sprigging::TabContour::Arch, 0.55),
        (NamedLook::Mixed, sprigging::TabContour::Leaf, 0.35),
    ] {
        let setup = Setup {
            look: look.look().tabs,
            ..Setup::default()
        };
        let paint = shown(&mut setup.open(App::default()));
        assert_eq!(paint.contour, contour);
        assert!((paint.strength - strength).abs() < 0.001);
    }
    let mut themed = Setup::default().open(App::default());
    let mut bare = Page::new(SHAPED_TABS_CSS, App::default(), view as fn(&App) -> Child);
    bare.layout_at(500.0, 200.0);
    let (themed, bare) = (shown(&mut themed), shown(&mut bare));
    assert_eq!(
        (themed.contour, themed.strength, themed.strip),
        (bare.contour, bare.strength, bare.strip)
    );
}

#[test]
fn less_motion_and_none_raise_the_other_tab_at_once() {
    use cambium_genet_winit_host::{Motion as SystemMotion, Preferences};
    for (motion, system, at_once) in [
        (Motion::Full, SystemMotion::Full, false),
        (Motion::Reduced, SystemMotion::Full, true),
        (Motion::None, SystemMotion::Full, true),
        (Motion::Full, SystemMotion::Reduced, true),
    ] {
        let setup = Setup {
            motion,
            ..Setup::default()
        };
        let mut page = setup.open(App::default());
        page.set_system_preferences(Preferences {
            motion: system,
            ..Preferences::default()
        });
        page.relayout();
        page.update(|app| app.selected = 0);
        page.set_press_clock(0.0);
        let there = near(shown(&mut page).raised.unwrap(), span(&page, 0));
        assert_eq!(there, at_once, "{motion:?} {system:?}");
    }
}

#[test]
fn states_come_from_the_tabs() {
    let mut page = Setup::default().open(App {
        disabled: Some(2),
        ..App::default()
    });
    for (at, touched) in [(0, true), (1, false), (2, false), (3, true)] {
        let (x, y) = middle(&page, at);
        page.move_to(x, y);
        page.relayout();
        let spans: Vec<_> = shown(&mut page)
            .touched
            .iter()
            .map(|touch| touch.span)
            .collect();
        match touched {
            true => assert!(near(spans[0], span(&page, at)), "tab {at}"),
            false => assert!(spans.is_empty(), "tab {at}"),
        }
    }
    let (x, y) = middle(&page, 0);
    page.press_at(x, y);
    page.set_press_clock(0.0);
    page.set_press_clock(500.0);
    assert_eq!(shown(&mut page).touched[0].press, 1.0);
    assert_eq!(page.state().selected, 1, "letting go is what selects");
    page.release_at(x, y);
    assert_eq!(page.state().selected, 0);

    let (x, y) = middle(&page, 2);
    page.click_at(x, y);
    assert_eq!(page.state().selected, 0, "it is disabled");
}

/// Ordinary tabs take a colour behind them under the pointer. A shaped one has its drawn tint.
#[test]
fn the_hover_colour_of_ordinary_tabs_is_not_behind_shaped_ones() {
    let tokens = Setup::default().theme();
    let tokens = tokens.css_custom_properties_for_mode(&Mode::Light).unwrap();
    let (controls, shaped) = (cambium::CONTROLS_CSS, SHAPED_TABS_CSS);
    for sheets in [[controls, shaped], [shaped, controls]] {
        for (vertical, is_ordinary) in [(false, false), (true, true)] {
            let app = App {
                vertical,
                ..App::default()
            };
            let sheet = format!("{tokens}\n{}\n{}", sheets[0], sheets[1]);
            let mut page = Page::new(sheet, app, view as fn(&App) -> Child);
            page.layout_at(600.0, 400.0);
            let behind = |page: &Page| {
                let tab = find(page, "tab", 2);
                page.computed_value(tab, "background-color").unwrap()
            };
            let resting = behind(&page);
            let (x, y) = middle(&page, 2);
            page.move_to(x, y);
            page.relayout();
            assert_eq!(behind(&page) != resting, is_ordinary, "{resting}");
        }
    }
}

#[test]
fn arrow_keys_pass_over_a_disabled_tab() {
    let mut page = Setup::default().open(App {
        disabled: Some(2),
        ..App::default()
    });
    page.tab(true);
    page.key_named(winit::keyboard::NamedKey::ArrowRight);
    assert_eq!(page.state().selected, 3);
    page.key_named(winit::keyboard::NamedKey::ArrowLeft);
    assert_eq!(page.state().selected, 1);
}

#[test]
fn the_panel_and_its_tab_name_each_other() {
    for closable in [false, true] {
        let page = Setup::default().open(App {
            closable,
            ..App::default()
        });
        let tab = page.with_dom(|dom| {
            let class = if closable { "tab-main" } else { "tab" };
            dom.all_with_class(dom.document(), class)[1]
        });
        let panel = find(&page, "shaped-tabs-panel", 0);
        let id = |node| attribute(&page, node, "id").expect("an id");
        assert_eq!(attribute(&page, tab, "aria-controls"), Some(id(panel)));
        assert_eq!(attribute(&page, panel, "aria-labelledby"), Some(id(tab)));
        assert_eq!(attribute(&page, panel, "role").as_deref(), Some("tabpanel"));
    }
}

#[test]
fn a_close_button_closes_and_is_no_press_on_its_tab() {
    let mut page = Setup::default().open(App {
        closable: true,
        ..App::default()
    });
    let [x, y, width, height] = rect(&page, "tab-close", 3);
    let (x, y) = (x + width / 2.0, y + height / 2.0);
    page.press_at(x, y);
    page.set_press_clock(0.0);
    page.set_press_clock(500.0);
    assert!(
        shown(&mut page)
            .touched
            .iter()
            .all(|touch| touch.press == 0.0)
    );
    page.release_at(x, y);
    assert_eq!(
        (page.state().closed.as_slice(), page.state().selected),
        (&[3][..], 1)
    );
}

#[test]
fn vertical_tabs_have_the_ordinary_look() {
    let mut page = Setup::default().open(App {
        vertical: true,
        ..App::default()
    });
    assert_eq!(page.with_dom(shape_key), None);
    assert!(page.leaves().descriptions().is_empty());
    let ([_, first, ..], [_, second, ..]) = (rect(&page, "tab", 0), rect(&page, "tab", 1));
    assert!(second > first, "one below the other");
    let (x, y) = middle(&page, 2);
    page.click_at(x, y);
    assert_eq!(page.state().selected, 2);
}

#[test]
fn every_look_conforms_in_light_and_dark() {
    // As in every strip whose tabs can be closed. See `catalog_conformance.rs`.
    let close_buttons = [Waiver::new(
        Rule::Children,
        Excused::Named(accesskit::Role::TabList, "Parts".into()),
        "it holds the buttons that close its tabs",
    )];
    for look in NamedLook::ALL {
        for mode in [Mode::Light, Mode::Dark] {
            for density in [Density::Compact, Density::Regular] {
                for closable in [false, true] {
                    let setup = Setup {
                        look: look.look().tabs,
                        mode: mode.clone(),
                        density,
                        ..Setup::default()
                    };
                    let mut page = setup.open(App {
                        closable,
                        disabled: Some(3),
                        ..App::default()
                    });
                    for focus in 0..3 {
                        if focus > 0 {
                            page.tab(true);
                        }
                        let report = page.conformance(&close_buttons);
                        let what = format!("{look:?} {mode:?} {density:?} {closable} {focus}");
                        assert!(report.findings.is_empty(), "{what}: {report}");
                    }
                }
            }
        }
    }
}
