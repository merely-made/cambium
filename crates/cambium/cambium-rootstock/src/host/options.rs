use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowFrame {
    #[default]
    Host,
    App,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AppFrameInsets {
    pub left: u32,
    pub right: u32,
    pub top: u32,
    pub bottom: u32,
}

pub struct HostOptions {
    pub presentation_choice: crate::PresentationChoice,
    pub wgpu_portable_scene: bool,
    pub force_full_dom_layout: bool,
    pub title: String,
    pub window_frame: WindowFrame,
    pub decorations: bool,
    pub app_frame_insets: AppFrameInsets,
    pub maximize_control_label: String,
    pub initial_logical_size: (f64, f64),
    pub initial_geometry: Option<WindowGeometry>,
    pub size_env: Option<(String, String)>,
    pub netrender: Box<dyn Fn() -> NetrenderOptions>,
    pub spatial_focus: bool,
    pub preferences: PreferenceChoices,
    /// How much a window remembers of what was done to it.
    pub history: cambium::history::HistoryLimits,
    pub ui_zoom: f32,
    pub fit_design: Option<(f32, f32)>,
    pub vector_images: Option<VectorImageSource>,
}

pub type VectorImageSource =
    std::rc::Rc<dyn Fn(&str, f32) -> Option<std::sync::Arc<dyn genet_livery::VectorImage>>>;

impl AppFrameInsets {
    pub const NONE: Self = Self {
        left: 0,
        right: 0,
        top: 0,
        bottom: 0,
    };

    pub const fn uniform(value: u32) -> Self {
        Self {
            left: value,
            right: value,
            top: value,
            bottom: value,
        }
    }

    pub const fn is_empty(self) -> bool {
        self.left == 0 && self.right == 0 && self.top == 0 && self.bottom == 0
    }

    pub fn scaled(self, layout_scale: f64) -> Self {
        let scaled = |value: u32| {
            (f64::from(value) * layout_scale)
                .round()
                .clamp(0.0, u32::MAX as f64) as u32
        };
        Self {
            left: scaled(self.left),
            right: scaled(self.right),
            top: scaled(self.top),
            bottom: scaled(self.bottom),
        }
    }
}

impl Default for HostOptions {
    fn default() -> Self {
        Self {
            presentation_choice: crate::PresentationChoice::Auto,
            wgpu_portable_scene: false,
            force_full_dom_layout: false,
            title: String::new(),
            window_frame: WindowFrame::Host,
            decorations: true,
            app_frame_insets: AppFrameInsets::NONE,
            maximize_control_label: "Maximize".into(),
            initial_logical_size: (1_100.0, 664.0),
            initial_geometry: None,
            size_env: None,
            netrender: Box::new(|| NetrenderOptions {
                tile_cache_size: Some(1024),
                enable_vello: true,
                ..Default::default()
            }),
            spatial_focus: true,
            preferences: PreferenceChoices::default(),
            history: Default::default(),
            ui_zoom: 1.0,
            fit_design: None,
            vector_images: None,
        }
    }
}

impl HostOptions {
    pub fn effective_window_frame(&self) -> WindowFrame {
        if self.decorations {
            self.window_frame
        } else {
            WindowFrame::App
        }
    }

    pub fn effective_app_frame_insets(&self) -> AppFrameInsets {
        if self.effective_window_frame() == WindowFrame::App {
            self.app_frame_insets
        } else {
            AppFrameInsets::NONE
        }
    }

    pub fn app_frame_is_transparent(&self) -> bool {
        !self.effective_app_frame_insets().is_empty()
    }
}
