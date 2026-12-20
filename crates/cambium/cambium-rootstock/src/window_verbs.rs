use std::cell::RefCell;
use std::rc::Rc;

mod invocation;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppRegion {
    #[default]
    NoDrag,
    Drag,
}

impl AppRegion {
    pub fn parse(value: &str) -> Self {
        match value.trim() {
            "drag" => Self::Drag,
            _ => Self::NoDrag,
        }
    }

    pub fn is_drag(self) -> bool {
        matches!(self, Self::Drag)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowCommand {
    Show,
    Minimize,
    ToggleMaximize,
    Drag,
    ShowSystemMenu,
    Resize(f64, f64),
    Close,
}

#[derive(Clone, Default)]
pub struct WindowCommands(Rc<RefCell<Vec<cambium::Invocation>>>);

impl WindowCommands {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&self, command: WindowCommand) {
        self.0.borrow_mut().push(command.invocation());
    }

    pub fn invoke(&self, invocation: &cambium::Invocation) -> Result<(), cambium::Outcome> {
        self.push(WindowCommand::from_invocation(invocation)?);
        Ok(())
    }

    pub fn show(&self) {
        self.push(WindowCommand::Show);
    }

    pub fn minimize(&self) {
        self.push(WindowCommand::Minimize);
    }

    pub fn toggle_maximize(&self) {
        self.push(WindowCommand::ToggleMaximize);
    }

    pub fn drag(&self) {
        self.push(WindowCommand::Drag);
    }

    pub fn show_system_menu(&self) {
        self.push(WindowCommand::ShowSystemMenu);
    }

    pub fn close(&self) {
        self.push(WindowCommand::Close);
    }

    pub fn drain(&self) -> Vec<WindowCommand> {
        std::mem::take(&mut *self.0.borrow_mut())
            .iter()
            .map(|invocation| {
                WindowCommand::from_invocation(invocation)
                    .expect("window invocation was validated before queuing")
            })
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
}

impl std::fmt::Debug for WindowCommands {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("WindowCommands")
            .field(&*self.0.borrow())
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WindowGeometry {
    pub position: (f64, f64),
    pub size: (f64, f64),
    pub maximized: bool,
}

impl WindowGeometry {
    pub fn is_reachable_on(&self, monitors: &[(f64, f64, f64, f64)]) -> bool {
        const NEEDED_ACROSS: f64 = 48.0;
        const NEEDED_DOWN: f64 = 8.0;
        const BAR: f64 = 32.0;

        let (x, y) = self.position;
        let (w, h) = self.size;
        if ![x, y, w, h].into_iter().all(f64::is_finite) || w <= 0.0 || h <= 0.0 {
            return false;
        }
        monitors.iter().any(|&(mx, my, mw, mh)| {
            let across = (x + w).min(mx + mw) - x.max(mx);
            let down = (y + BAR).min(my + mh) - y.max(my);
            across >= NEEDED_ACROSS && down >= NEEDED_DOWN
        })
    }
}
