use genet_host_api::EngineProfile;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowingMode {
    Headed,
    Headless,
}

impl WindowingMode {
    pub fn from_headless_flag(headless: bool) -> Self {
        match headless {
            true => Self::Headless,
            false => Self::Headed,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DesktopHostProfile {
    pub engine: EngineProfile,
    pub windowing: WindowingMode,
}

impl DesktopHostProfile {
    pub fn new(engine: EngineProfile, windowing: WindowingMode) -> Self {
        Self { engine, windowing }
    }
}
