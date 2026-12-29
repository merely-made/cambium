//! A single-document window for readers selected by the host after loading.
mod accessibility;
mod bar;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use inker::{
    DocumentA11yActionRequest, SessionButtonState, SessionCursor, SessionFocusDirection,
    SessionInput, SessionKey, SessionNavigationCommand, SessionPointerButton, SessionScrollKey,
};
use netrender::Scene;
use pelt_core::{PeltController, PeltHostEffect};
use winit::window::Window;

use crate::static_viewer::windowed::{ViewerAction, ViewerContent, WindowConfig};
use crate::static_viewer::{StaticViewerOutcome, ViewerScrollKey, run_headed_with};
use accessibility::Accessibility;
use bar::{Bar, Command, Text};

/// The application owns admission, loading, trust and session selection. All
/// coordinates here are logical pixels local to the document viewport.
pub trait DocumentHost {
    /// Drain available results without blocking. Return true if the view changed.
    fn poll(&mut self) -> bool;
    /// More results are expected from a worker.
    fn pending(&self) -> bool;
    fn frame(&mut self, width: u32, height: u32) -> Scene;
    fn input(&mut self, input: SessionInput) -> PeltHostEffect;
    fn navigation(&mut self, command: SessionNavigationCommand);
    fn scroll_by(&mut self, dx: f32, dy: f32) -> bool;
    fn scroll_for_key(&mut self, key: SessionScrollKey) -> bool;
    fn controller(&self) -> Option<&PeltController<Scene>>;
    /// Include the origin and identity details while waiting for trust.
    fn status(&self) -> &str;
    fn trust_pending(&self) -> bool;
    fn decide_trust(&mut self, accept: bool);
    /// A loaded document frame can count towards a requested frame limit.
    fn ready(&self) -> bool;
    fn presented(&mut self) {}
    fn accessibility_action(&mut self, _request: &DocumentA11yActionRequest) -> bool {
        false
    }
    fn markdown_enabled(&self) -> Option<bool> {
        None
    }
    fn toggle_markdown(&mut self) {}
}

/// Use Pelt's ordinary single-document event loop and presentation path.
///
/// # Errors
/// Returns window, GPU, event loop, and incomplete frame-limit errors.
pub fn run_document_viewer(
    host: impl DocumentHost + 'static,
    size: Option<(u32, u32)>,
    frames: Option<u32>,
) -> Result<StaticViewerOutcome, String> {
    let config = WindowConfig {
        size: size.map(|(w, h)| (w.max(1), h.max(1))),
        frames: frames.map(|n| n.max(1)),
        ..Default::default()
    };
    let outcome = run_headed_with(config, DocumentViewer::new(host))?;
    if frames.is_some_and(|n| outcome.redraws < n.max(1)) {
        return Err("window closed before the requested document frames were presented".into());
    }
    Ok(outcome)
}

struct DocumentViewer<H> {
    host: H,
    text: Text,
    bar: Bar,
    accessibility: Accessibility,
    focused: Option<Command>,
    pressed: Option<Command>,
    shown_prompt: Option<String>,
}

fn handled() -> ViewerAction {
    ViewerAction {
        redraw: true,
        handled: true,
        ..Default::default()
    }
}

impl<H: DocumentHost> DocumentViewer<H> {
    fn new(host: H) -> Self {
        Self {
            host,
            text: Text::default(),
            bar: Bar::default(),
            accessibility: Accessibility::default(),
            focused: None,
            pressed: None,
            shown_prompt: None,
        }
    }

    fn prompt_visible(&self) -> bool {
        self.host.trust_pending() && self.shown_prompt.as_deref() == Some(self.host.status())
    }

    fn activate(&mut self, command: Command) {
        self.pressed = None;
        self.focused = None;
        if self.host.trust_pending() {
            match command {
                Command::Accept if self.prompt_visible() && self.bar.has(Command::Accept) => {
                    self.host.decide_trust(true);
                },
                Command::Reject | Command::Stop => self.host.decide_trust(false),
                _ => return,
            }
            self.shown_prompt = None;
            return;
        }
        let navigation = match command {
            Command::Back => SessionNavigationCommand::Back,
            Command::Forward => SessionNavigationCommand::Forward,
            Command::Reload => SessionNavigationCommand::Reload,
            Command::Stop => SessionNavigationCommand::Stop,
            Command::Markdown if self.host.markdown_enabled().is_some() => {
                self.host.toggle_markdown();
                return;
            },
            _ => return,
        };
        self.host.navigation(navigation);
    }

    fn key(&mut self, input: SessionInput) -> ViewerAction {
        let SessionInput::Key {
            key,
            state: SessionButtonState::Pressed,
            modifiers,
            repeat,
        } = &input
        else {
            return self.host.input(input);
        };
        match key {
            SessionKey::Escape => self.activate(Command::Stop),
            SessionKey::Tab if self.host.trust_pending() || self.focused.is_some() => {
                self.focused = self.bar.next(self.focused, modifiers.shift);
            },
            SessionKey::Tab => {
                let direction = if modifiers.shift {
                    SessionFocusDirection::Backward
                } else {
                    SessionFocusDirection::Forward
                };
                return self.host.input(SessionInput::FocusMove(direction));
            },
            SessionKey::Enter | SessionKey::Space if self.focused.is_some() => {
                if !repeat && let Some(command) = self.focused {
                    self.activate(command);
                }
            },
            _ if self.host.trust_pending() => {},
            SessionKey::Character(text)
                if (modifiers.control || modifiers.meta) && text.eq_ignore_ascii_case("m") =>
            {
                if !repeat {
                    self.activate(Command::Markdown);
                }
            },
            _ => return self.host.input(input),
        }
        handled()
    }

    fn handle_input(&mut self, input: SessionInput) -> ViewerAction {
        match input {
            SessionInput::Focus(focused) => {
                self.accessibility.focus(focused);
                if !focused {
                    self.pressed = None;
                    self.focused = None;
                }
            },
            SessionInput::Cancel => self.pressed = None,
            SessionInput::PointerMoved { x, y, .. }
                if self.host.trust_pending() || y >= self.bar.top =>
            {
                return ViewerAction {
                    cursor: Some(if self.bar.hit(x, y).is_some() {
                        SessionCursor::Pointer
                    } else {
                        SessionCursor::Default
                    }),
                    ..Default::default()
                };
            },
            SessionInput::PointerButton {
                button: SessionPointerButton::Primary,
                x,
                y,
                state,
                ..
            } => {
                let target = self.bar.hit(x, y);
                if self.host.trust_pending() || y >= self.bar.top || self.pressed.is_some() {
                    match state {
                        SessionButtonState::Pressed => {
                            self.pressed = target;
                            self.focused = target;
                        },
                        SessionButtonState::Released => {
                            if let Some(command) = self.pressed.take()
                                && target == Some(command)
                            {
                                self.activate(command);
                            }
                        },
                    }
                    return handled();
                }
                self.focused = None;
            },
            SessionInput::Key {
                state: SessionButtonState::Pressed,
                ..
            } => return self.key(input),
            _ => {},
        }
        if self.host.trust_pending() {
            return ViewerAction::default();
        }
        self.host.input(input)
    }
}

impl<H: DocumentHost> ViewerContent for DocumentViewer<H> {
    fn title(&self) -> Option<String> {
        self.host.controller()?.title()
    }

    fn address(&self) -> Option<&str> {
        Some(self.host.controller()?.address())
    }

    fn frame(&mut self, width: u32, height: u32) -> Scene {
        if self.host.trust_pending() != self.shown_prompt.is_some()
            || (self.host.trust_pending() && !self.prompt_visible())
        {
            self.pressed = None;
            self.focused = None;
            self.shown_prompt = None;
        }
        self.bar = Bar::layout(&mut self.text, &self.host, width, height);
        let mut scene = self.host.frame(width, (self.bar.top as u32).max(1));
        scene.viewport_height = height;
        self.bar.paint(&mut scene, self.focused);
        scene
    }

    fn presented(&mut self, window: &Arc<dyn Window>, limited: bool) -> Result<bool, String> {
        self.host.presented();
        window.set_title(&crate::static_viewer::pelt_window_title(
            self.title().as_deref(),
            self.address(),
        ));
        self.shown_prompt = self
            .host
            .trust_pending()
            .then(|| self.host.status().to_owned());
        self.accessibility
            .publish(window, &self.host, &self.bar, self.focused);
        if limited && !self.host.ready() && !self.host.pending() && !self.host.trust_pending() {
            return Err(format!("document did not load: {}", self.host.status()));
        }
        Ok(self.host.ready() && !self.host.trust_pending())
    }

    fn navigation(&mut self, command: SessionNavigationCommand) -> ViewerAction {
        self.pressed = None;
        self.focused = None;
        if !self.host.trust_pending() {
            self.host.navigation(command);
        }
        handled()
    }

    fn input(&mut self, input: SessionInput) -> ViewerAction {
        let mut effect = self.handle_input(input);
        // Host history can consume navigation without changing the source scene.
        effect.redraw |= effect.handled || effect.error.is_some();
        effect
    }

    fn scroll_at(&mut self, _x: f32, y: f32, dx: f32, dy: f32) -> bool {
        y < self.bar.top && self.scroll_by(dx, dy)
    }

    fn scroll_by(&mut self, dx: f32, dy: f32) -> bool {
        !self.host.trust_pending() && self.host.scroll_by(dx, dy)
    }

    fn scroll_for_key(&mut self, key: ViewerScrollKey) -> bool {
        !self.host.trust_pending()
            && self.host.scroll_for_key(match key {
                ViewerScrollKey::Up => SessionScrollKey::LineUp,
                ViewerScrollKey::Down => SessionScrollKey::LineDown,
                ViewerScrollKey::PageUp => SessionScrollKey::PageUp,
                ViewerScrollKey::PageDown => SessionScrollKey::PageDown,
                ViewerScrollKey::Home => SessionScrollKey::Home,
                ViewerScrollKey::End => SessionScrollKey::End,
                ViewerScrollKey::Left | ViewerScrollKey::Right => return false,
            })
    }

    fn pending(&self) -> bool {
        self.host.pending()
    }

    fn poll(&mut self) -> bool {
        self.host.poll()
    }

    fn pump(&mut self, _now_ms: f64) -> bool {
        for request in self.accessibility.drain() {
            self.accessibility_request(request);
        }
        false
    }
}
