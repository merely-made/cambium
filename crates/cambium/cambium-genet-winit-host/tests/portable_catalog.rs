//! The portable renderer refuses a whole frame over one thing it can't draw, and the page
//! then keeps showing the last one.

use std::path::Path;

use cambium::{
    AnyView, COMMAND_MENU_BAR_CSS, CommandItem, CommandMenuBarState, GenetCtx, GenetElement,
    RadioGroup, SHELL_CSS, command_menu_bar, component, el, radio_group,
};
use cambium_genet_winit_host::Harness;
use layout_dom_api::{LayoutDom as _, LayoutDomMut as _};
use netrender::vello_backends::{CpuSession, SparseResourceLimits};
use paint_list_render::bundle::CheckedCapture;
use taproot::Selector;

type Child = Box<dyn AnyView<RadioGroup, (), GenetCtx, GenetElement>>;
type Page = Harness<RadioGroup, fn(&RadioGroup) -> Child, Child>;

struct Picture {
    width: usize,
    bytes: Vec<u8>,
}

impl Picture {
    fn of(page: &mut Page) -> Result<Self, String> {
        let capture = page
            .capture_portable()
            .map_err(|refused| format!("{refused:?}"))?;
        let checked = CheckedCapture::new(capture).map_err(|refused| format!("{refused:?}"))?;
        let translated = checked
            .translate()
            .map_err(|refused| format!("{refused:?}"))?;
        if !translated.box_shadow_masks.is_empty() {
            return Err("a shadow needs a mask".into());
        }
        let mut session = CpuSession::new(SparseResourceLimits::default());
        let frame = session
            .render(&translated.scene)
            .map_err(|refused| format!("{refused:?}"))?;
        Ok(Self {
            width: translated.scene.viewport_width as usize,
            bytes: frame.data_as_u8_slice().to_vec(),
        })
    }

    fn at(&self, x: f32, y: f32) -> [u8; 4] {
        let start = (y as usize * self.width + x as usize) * 4;
        self.bytes[start..start + 4].try_into().expect("inside")
    }
}

fn first(page: &Page, class: &str) -> (f32, f32, f32, f32) {
    page.with_dom(|dom| dom.all_with_class(dom.document(), class))
        .first()
        .and_then(|node| page.painted_rect(*node))
        .unwrap_or_else(|| panic!("{class} is laid out"))
}

fn empty(_: &RadioGroup) -> Child {
    Box::new(el("div", ()))
}

#[test]
fn everything_in_the_catalog_can_be_drawn() {
    for (name, width) in [("narrow", 420.0), ("regular", 1180.0)] {
        let page = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../cambium/tests/fixtures/component_catalog_{name}.html"
        ));
        let page = std::fs::read_to_string(page).expect("the catalog's committed page");
        let (sheet, markup) = page
            .split_once("<style>")
            .and_then(|(_, rest)| rest.split_once("</style>"))
            .expect("a sheet, then the markup");
        let mut page = Page::new(format!("{sheet}{SHELL_CSS}"), RadioGroup::new(0), empty);
        let root = page.runner().root();
        page.runner()
            .dom()
            .borrow_mut()
            .set_inner_html(root, markup);
        page.layout_at(width, 900.0);
        for class in ["radio-indicator", "overlay-surface-panel", "action-item"] {
            let (_, _, width, height) = first(&page, class);
            assert!(width > 0.0 && height > 0.0, "{name}: {class} has a size");
        }
        if let Err(refused) = Picture::of(&mut page) {
            panic!("{name}: {refused}");
        }
    }
}

fn menus(_: &RadioGroup) -> Child {
    Box::new(component(
        vec![CommandItem::new("View").with_children([CommandItem::new("Outline")])],
        |_| CommandMenuBarState::default(),
        |_, _, _| {},
        |items, state| Box::new(command_menu_bar(state, items, false)),
        |_: &mut RadioGroup, _| {},
    ))
}

#[test]
fn an_open_menu_can_be_drawn() {
    let mut page = Page::new(COMMAND_MENU_BAR_CSS, RadioGroup::new(0), menus);
    page.layout_at(400.0, 300.0);
    assert!(page.click_on(&Selector::role("menuitem")));
    first(&page, "command-menu-bar-menu");
    if let Err(refused) = Picture::of(&mut page) {
        panic!("{refused}");
    }
}

fn radios(state: &RadioGroup) -> Child {
    Box::new(radio_group(state, &["Map", "List"]))
}

#[test]
fn a_selected_radio_button_shows_a_ring_and_a_dot() {
    let sheet = format!(".radio {{ color:rgb(200, 0, 0); }} {SHELL_CSS}");
    let mut page = Page::new(sheet, RadioGroup::new(0), radios);
    page.layout_at(200.0, 80.0);
    let picture = Picture::of(&mut page).expect("drawn");
    let (x, y, width, height) = first(&page, "radio-indicator");
    assert_eq!((width, height), (14.0, 14.0));
    let (across, down) = (x + 7.0, y + 7.0);
    let ink = [200, 0, 0, 255];
    assert_eq!(picture.at(across, down), ink, "the dot");
    assert_eq!(picture.at(x + 1.5, down), ink, "the ring");
    for (dx, dy) in [(-3.5, 0.0), (3.5, 0.0), (0.0, -3.5), (0.0, 3.5)] {
        let gap = picture.at(across + dx, down + dy);
        assert_eq!(gap, [0, 0, 0, 0], "between them at {dx}, {dy}");
    }
    assert_eq!(picture.at(x, y), [0, 0, 0, 0], "a circle's corner is empty");
}
