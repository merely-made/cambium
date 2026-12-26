use crate::Theme;
use crate::library::{validate_definition, validate_user_theme};
use crate::theme::registry::{Harmony, Mode, ThemeRegistry, ThemeSource, ThemeTokenSet};
use crate::theme::seed::derive_from_def_for_mode;
use tinct::Seeds;

#[derive(Clone, Debug)]
pub enum Edit {
    Name(String),
    Typography(crate::Typography),
    Seeds(Seeds),
    Harmony(Harmony),
    HighContrast(bool),
    DefaultMode(Mode),
    ModeSheet {
        mode: Mode,
        rules: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Preview {
    Tokens(ThemeTokenSet),
    Stylesheet(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkshopError {
    UnknownTheme,
    BuiltInRequiresFork,
    InvalidIdentity,
    IdentityInUse,
    SourceChanged,
    CustomModeNeedsCalculator,
    InvalidTheme(String),
}

impl std::fmt::Display for WorkshopError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownTheme => f.write_str("The theme was not found."),
            Self::BuiltInRequiresFork => f.write_str("Fork a built-in theme before editing it."),
            Self::InvalidIdentity => f.write_str("A theme needs a nonempty id and name."),
            Self::IdentityInUse => f.write_str("Another theme already uses this id."),
            Self::SourceChanged => {
                f.write_str("The saved theme changed or was removed while editing.")
            },
            Self::CustomModeNeedsCalculator => {
                f.write_str("This custom mode needs a calculator or stylesheet.")
            },
            Self::InvalidTheme(reason) => write!(f, "The theme could not be saved: {reason}"),
        }
    }
}

impl std::error::Error for WorkshopError {}

#[derive(Clone, Debug)]
pub struct ThemeDraft {
    draft: Theme,
    baseline: Theme,
    registered: Option<Theme>,
    undo: Vec<Theme>,
    redo: Vec<Theme>,
}

impl ThemeDraft {
    pub fn open(registry: &ThemeRegistry, id: &str) -> Result<Self, WorkshopError> {
        let theme = registry.theme_def(id).ok_or(WorkshopError::UnknownTheme)?;
        if theme.source != ThemeSource::User {
            return Err(WorkshopError::BuiltInRequiresFork);
        }
        Ok(Self::new(theme.clone(), Some(theme.clone())))
    }

    pub fn fork(
        registry: &ThemeRegistry,
        source_id: &str,
        id: &str,
        name: &str,
    ) -> Result<Self, WorkshopError> {
        let theme = registry
            .theme_def(source_id)
            .ok_or(WorkshopError::UnknownTheme)?
            .clone();
        Self::fork_theme(registry, &theme, id, name)
    }

    pub fn from_theme(mut theme: Theme) -> Result<Self, WorkshopError> {
        theme.id = theme.id.trim().to_ascii_lowercase();
        if theme.id.is_empty() || theme.name.trim().is_empty() {
            return Err(WorkshopError::InvalidIdentity);
        }
        if theme.source != ThemeSource::User {
            return Err(WorkshopError::BuiltInRequiresFork);
        }
        if ThemeRegistry::default().theme_def(&theme.id).is_some() {
            return Err(WorkshopError::IdentityInUse);
        }
        validate_user_theme(&theme).map_err(WorkshopError::InvalidTheme)?;
        Ok(Self::new(theme, None))
    }

    pub fn fork_theme(
        registry: &ThemeRegistry,
        source: &Theme,
        id: &str,
        name: &str,
    ) -> Result<Self, WorkshopError> {
        let id = id.trim().to_ascii_lowercase();
        if id.is_empty() || name.trim().is_empty() {
            return Err(WorkshopError::InvalidIdentity);
        }
        if registry.theme_def(&id).is_some() {
            return Err(WorkshopError::IdentityInUse);
        }
        validate_definition(source).map_err(WorkshopError::InvalidTheme)?;
        let mut theme = source.clone();
        theme.id = id;
        theme.name = name.to_owned();
        theme.source = ThemeSource::User;
        Self::from_theme(theme)
    }

    fn new(theme: Theme, registered: Option<Theme>) -> Self {
        Self {
            baseline: theme.clone(),
            draft: theme,
            registered,
            undo: vec![],
            redo: vec![],
        }
    }

    pub fn theme(&self) -> &Theme {
        &self.draft
    }

    pub fn is_dirty(&self) -> bool {
        self.registered.is_none() || self.draft != self.baseline
    }

    pub fn edit(&mut self, edit: Edit) -> bool {
        let mut next = self.draft.clone();
        match edit {
            Edit::Name(name) => next.name = name,
            Edit::Typography(typography) => next.typography = typography,
            Edit::Seeds(seeds) => {
                if seeds.primary != next.seeds.primary {
                    next.accents = Default::default();
                }
                next.seeds = seeds;
            },
            Edit::Harmony(harmony) => next.harmony = harmony,
            Edit::HighContrast(high_contrast) => next.high_contrast = high_contrast,
            Edit::DefaultMode(mode) => {
                if matches!(mode, Mode::Custom(_)) {
                    return false;
                }
                next.seeds.dark = mode.dark();
                next.high_contrast = mode.high_contrast();
            },
            Edit::ModeSheet { mode, rules } => {
                if rules.is_empty() {
                    next.mode_sheets.remove(&mode.as_key());
                } else {
                    next.mode_sheets.insert(mode.as_key(), rules);
                }
            },
        }
        if next == self.draft {
            return false;
        }
        self.undo.push(std::mem::replace(&mut self.draft, next));
        self.redo.clear();
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.draft, previous));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.draft, next));
        true
    }

    pub fn discard(&mut self) {
        self.draft = self.baseline.clone();
        self.undo.clear();
        self.redo.clear();
    }

    pub fn preview(&self, mode: &Mode) -> Result<Preview, WorkshopError> {
        self.draft
            .typography
            .validate()
            .map_err(WorkshopError::InvalidTheme)?;
        if let Some(rules) = self.draft.mode_sheet(mode) {
            let mut sheets = Vec::new();
            let fonts = self.draft.typography.css_custom_properties();
            if !fonts.is_empty() {
                sheets.push(fonts);
            }
            if !self.draft.measures.is_default() {
                sheets.push(self.draft.measures.css_custom_properties());
            }
            if !self.draft.buttons.is_default() {
                sheets.push(self.draft.buttons.css_custom_properties());
            }
            sheets.extend(rules.clone());
            return Ok(Preview::Stylesheet(sheets));
        }
        if matches!(mode, Mode::Custom(_)) {
            return Err(WorkshopError::CustomModeNeedsCalculator);
        }
        Ok(Preview::Tokens(derive_from_def_for_mode(&self.draft, mode)))
    }

    pub fn commit(&mut self, registry: &mut ThemeRegistry) -> Result<(), WorkshopError> {
        if self.draft.name.trim().is_empty() {
            return Err(WorkshopError::InvalidIdentity);
        }
        let current = registry.theme_def(&self.draft.id);
        match &self.registered {
            Some(expected) if current != Some(expected) => {
                return Err(WorkshopError::SourceChanged);
            },
            None if current.is_some() => return Err(WorkshopError::IdentityInUse),
            _ => {},
        }
        validate_user_theme(&self.draft).map_err(WorkshopError::InvalidTheme)?;
        registry
            .add_user_theme(self.draft.clone())
            .map_err(WorkshopError::InvalidTheme)?;
        self.baseline = self.draft.clone();
        self.registered = Some(self.draft.clone());
        self.undo.clear();
        self.redo.clear();
        Ok(())
    }
}
