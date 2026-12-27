use cambium_rootstock::{PressCadence, TitlebarInsets};
use genet_scripted_dom::NodeId;
use layout_dom_api::{LayoutDom, LocalName, Namespace};

use crate::{AppRegion, WindowCommand, WindowGeometry};

pub fn frame_window_attributes(frame: crate::WindowFrame) -> winit::window::WindowAttributes {
    let attributes = winit::window::WindowAttributes::default();
    if frame == crate::WindowFrame::Host {
        return attributes;
    }
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::WindowAttributesMacOS;
        attributes.with_platform_attributes(Box::new(
            WindowAttributesMacOS::default()
                .with_titlebar_transparent(true)
                .with_fullsize_content_view(true)
                .with_title_hidden(true),
        ))
    }
    #[cfg(not(target_os = "macos"))]
    attributes.with_decorations(false)
}

fn remember_geometry(previous: Option<WindowGeometry>, current: WindowGeometry) -> WindowGeometry {
    if current.maximized {
        let mut restored = previous.unwrap_or(current);
        restored.maximized = true;
        restored
    } else {
        current
    }
}

#[cfg(test)]
use crate::WindowCommands;

/// Tells a double press on a title bar.
pub struct ClickCadence(PressCadence);

impl ClickCadence {
    pub fn new() -> Self {
        Self(PressCadence::up_to(2))
    }

    pub fn press(&mut self, at: (f32, f32), now: cambium_rootstock::Instant) -> bool {
        self.0.press(at, now) == 2
    }
}

pub(crate) fn app_region_of(layout: &cambium_rootstock::OwnedLayout, node: NodeId) -> AppRegion {
    layout
        .computed_value(node, "app-region")
        .or_else(|| layout.computed_custom_property(node, "app-region"))
        .map(|v| AppRegion::parse(&v))
        .unwrap_or_default()
}

fn window_control_node<D>(dom: &D, root: NodeId, accessible_label: &str) -> Option<NodeId>
where
    D: LayoutDom<NodeId = NodeId>,
{
    fn find<D>(dom: &D, node: NodeId, button: &LocalName, accessible_label: &str) -> Option<NodeId>
    where
        D: LayoutDom<NodeId = NodeId>,
    {
        let role = dom.attribute(node, &Namespace::from(""), &LocalName::from("role"));
        let label = dom.attribute(node, &Namespace::from(""), &LocalName::from("aria-label"));
        let button_element = dom
            .element_name(node)
            .is_some_and(|name| &name.local == button);
        if (button_element || role.is_some_and(|value| value.eq_ignore_ascii_case("button")))
            && label.is_some_and(|value| value == accessible_label)
        {
            return Some(node);
        }
        dom.dom_children(node)
            .find_map(|child| find(dom, child, button, accessible_label))
    }

    find(dom, root, &LocalName::from("button"), accessible_label)
}

pub(crate) fn window_control_rect<D>(
    dom: &D,
    root: NodeId,
    layout: &cambium_rootstock::OwnedLayout,
    accessible_label: &str,
) -> Option<(f32, f32, f32, f32)>
where
    D: LayoutDom<NodeId = NodeId>,
{
    let node = window_control_node(dom, root, accessible_label)?;
    layout.painted_rect(dom, node)
}

impl<State, Logic, V, T> crate::WinitHost<State, Logic, V, T>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: cambium_rootstock::meristem_bounds::RootView<State>,
    T: cambium_rootstock::HostTree<State>,
{
    pub(crate) fn app_region_at(&self, x: f32, y: f32) -> AppRegion {
        let (Some(node), Some(layout)) = (self.hit_at(x, y), self.layout()) else {
            return AppRegion::NoDrag;
        };
        app_region_of(layout, node)
    }

    /// Whether a press here takes hold of the window. A control inside a drag region doesn't, or
    /// it would never hear its click.
    fn is_window_handle(&self, x: f32, y: f32) -> bool {
        let (Some(node), Some(layout)) = (self.hit_at(x, y), self.layout()) else {
            return false;
        };
        let Some(runner) = self.s.runner.as_ref() else {
            return false;
        };
        let around = runner.click_target(node).and_then(|control| {
            let dom = runner.dom();
            let dom = dom.borrow();
            dom.parent(control)
        });
        app_region_of(layout, node).is_drag()
            && !around.is_some_and(|around| app_region_of(layout, around).is_drag())
    }

    pub(crate) fn press_left(&mut self) {
        let (x, y) = self.cursor();
        let handle = self.is_window_handle(x, y);
        let now = cambium_rootstock::Instant::now();
        let doubled = self.cadence.press((x, y), now);
        let presses = self.presses.press((x, y), now);

        self.press_again(presses);

        if !handle {
            return;
        }
        if self
            .s
            .runner
            .as_ref()
            .is_some_and(|runner| runner.default_prevented())
        {
            return;
        }
        // The system has the pointer now, and whatever it does with it is no click.
        self.call_off_click();
        if doubled {
            self.perform(WindowCommand::ToggleMaximize);
        } else {
            self.perform(WindowCommand::Drag);
        }
    }

    pub(crate) fn press_right(&mut self) {
        let (x, y) = self.cursor();
        let region = self.app_region_at(x, y);

        self.secondary_press();

        if !region.is_drag() {
            return;
        }
        if self
            .s
            .runner
            .as_ref()
            .is_some_and(|runner| runner.default_prevented())
        {
            return;
        }
        self.perform(WindowCommand::ShowSystemMenu);
    }

    pub(crate) fn perform(&mut self, command: WindowCommand) {
        self.performed.push(command);
        if let WindowCommand::Resize(w, h) = command {
            if let Some(window) = self.native_window.as_ref() {
                let _ = window.request_surface_size(winit::dpi::LogicalSize::new(w, h).into());
                window.request_redraw();
            }
            return;
        }
        if matches!(command, WindowCommand::Close) {
            self.refresh_geometry();
            self.request_close(crate::CloseRequest::Command);
            return;
        }
        let Some(window) = self.native_window.as_ref() else {
            if matches!(command, WindowCommand::Show) {
                self.s.hidden = false;
            }
            return;
        };
        match command {
            WindowCommand::Resize(..) => {},
            WindowCommand::Show => {
                if !self.reveal_on_present {
                    window.set_visible(true);
                    window.set_minimized(false);
                }
                window.request_redraw();
                self.s.hidden = false;
            },
            WindowCommand::Minimize => window.set_minimized(true),
            WindowCommand::ToggleMaximize => window.set_maximized(!window.is_maximized()),
            WindowCommand::Drag => {
                let _ = window.drag_window();
            },
            WindowCommand::ShowSystemMenu => {
                let (x, y) = self.cursor();
                let zoom = f64::from(self.ui_zoom());
                window.show_window_menu(winit::dpi::Position::Logical(
                    winit::dpi::LogicalPosition::new(x as f64 * zoom, y as f64 * zoom),
                ));
            },
            WindowCommand::Close => unreachable!("close returned above"),
        }
    }

    pub(crate) fn run_window_commands(&mut self) {
        for command in self.s.commands.drain() {
            self.perform(command);
        }
    }

    pub(crate) fn geometry(&self) -> Option<WindowGeometry> {
        let window = self.native_window.as_ref()?;
        if window.is_minimized() == Some(true) {
            return None;
        }
        let scale = window.scale_factor();
        let maximized = window.is_maximized();
        let position = window
            .outer_position()
            .map(|p| (p.x as f64 / scale, p.y as f64 / scale))
            .unwrap_or((0.0, 0.0));
        let size = window.surface_size();
        Some(WindowGeometry {
            position,
            size: (size.width as f64 / scale, size.height as f64 / scale),
            maximized,
        })
    }

    /// The window has another place or size on the screen.
    pub(crate) fn moved(&mut self) {
        if let Some(a11y) = self.s.a11y.as_mut() {
            a11y.window_moved();
        }
        self.refresh_geometry();
    }

    pub(crate) fn refresh_geometry(&mut self) {
        let Some(current) = self.geometry() else {
            return;
        };
        self.restored_geometry = Some(remember_geometry(self.restored_geometry, current));
        self.core.s.geometry = self.restored_geometry;
    }
}

#[cfg(test)]
mod tests;

#[cfg(not(target_os = "macos"))]
pub(crate) fn titlebar_insets(_window: &dyn winit::window::Window) -> TitlebarInsets {
    TitlebarInsets::NONE
}

#[cfg(target_os = "macos")]
pub(crate) fn titlebar_insets(window: &dyn winit::window::Window) -> TitlebarInsets {
    use objc2_app_kit::NSWindowButton;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = window.window_handle() else {
        return TitlebarInsets::NONE;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return TitlebarInsets::NONE;
    };
    let view: &objc2_app_kit::NSView = unsafe { handle.ns_view.cast().as_ref() };
    let Some(ns_window) = view.window() else {
        return TitlebarInsets::NONE;
    };
    let mut right = 0.0f32;
    let mut bottom = 0.0f32;
    for which in [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ] {
        let Some(button) = ns_window.standardWindowButton(which) else {
            continue;
        };
        let in_view = view.convertRect_fromView(button.bounds(), Some(&button));
        right = right.max((in_view.origin.x + in_view.size.width) as f32);
        bottom = bottom.max((in_view.origin.y + in_view.size.height) as f32);
    }
    if right <= 0.0 {
        return TitlebarInsets::NONE;
    }
    const GUTTER: f32 = 8.0;
    TitlebarInsets {
        left: right + GUTTER,
        right: 0.0,
        height: bottom.max(28.0),
    }
}

#[cfg(test)]
mod titlebar_tests {
    use super::*;

    #[test]
    fn the_area_is_the_window_minus_the_reserved_edges() {
        let insets = TitlebarInsets {
            left: 78.0,
            right: 0.0,
            height: 28.0,
        };
        assert_eq!(insets.titlebar_area(1000.0), (78.0, 0.0, 922.0, 28.0));
    }

    #[test]
    fn a_window_narrower_than_its_controls_publishes_nothing() {
        let insets = TitlebarInsets {
            left: 78.0,
            right: 40.0,
            height: 28.0,
        };
        let (x, _, width, _) = insets.titlebar_area(50.0);
        assert_eq!(x, 78.0);
        assert_eq!(width, 0.0);
    }

    #[test]
    fn reserving_nothing_publishes_a_full_width_zero_height_area() {
        assert_eq!(
            TitlebarInsets::NONE.titlebar_area(800.0),
            (0.0, 0.0, 800.0, 0.0)
        );
    }

    #[test]
    fn the_declarations_name_all_four_properties() {
        let text = TitlebarInsets {
            left: 78.0,
            right: 0.0,
            height: 28.0,
        }
        .declarations(1000.0);
        for property in [
            "--titlebar-area-x: 78px",
            "--titlebar-area-y: 0px",
            "--titlebar-area-width: 922px",
            "--titlebar-area-height: 28px",
        ] {
            assert!(text.contains(property), "{property} in {text}");
        }
    }
}
