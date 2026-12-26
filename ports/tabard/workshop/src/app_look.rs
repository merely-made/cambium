//! What an app looks like now: as its own sheet draws it, or as a theme does. The person's choice
//! and the system's preferences decide together.

use cambium::preferences::{AppPreferences, PreferenceChoices, Preferences};
use tabard::theme::choice::ThemeChoice;
use tabard::theme::registry::ThemeRegistry;
use tabard::{
    ModeExportError, ResolvedThemeChoice, SystemLook, Theme, ThemeChoiceDiagnostic,
    resolve_theme_choice_in, resolve_theme_in,
};

use crate::system_look;

#[derive(Clone, Debug)]
pub struct AppLook {
    own: Theme,
    choice: ThemeChoice,
    preferences: AppPreferences,
    theme: Option<ResolvedThemeChoice>,
}

impl AppLook {
    /// An app whose own sheet looks like the theme `own` in its usual mode.
    pub fn new(own: Theme) -> Self {
        Self {
            choice: ThemeChoice::new(own.id.clone(), None),
            own,
            preferences: AppPreferences::default(),
            theme: None,
        }
    }

    /// The theme to draw over the app's own sheet, which is enough by itself where this is None.
    pub fn theme(&self) -> Option<&ResolvedThemeChoice> {
        self.theme.as_ref()
    }

    pub fn choice(&self) -> &ThemeChoice {
        &self.choice
    }

    /// The same choice, but light or dark is left to the system.
    pub fn choice_by_system(&self) -> ThemeChoice {
        ThemeChoice {
            scheme_by_system: true,
            ..self.choice.clone()
        }
    }

    pub fn preferences(&self) -> AppPreferences {
        self.preferences
    }

    /// The look after another choice. Its theme has to exist, and has to have the mode.
    pub fn with(&self, registry: &ThemeRegistry, choice: ThemeChoice) -> Result<Self, String> {
        let theme = match choice.theme_id == self.own.id {
            true => Some(&self.own),
            false => registry.theme_def(&choice.theme_id),
        };
        let theme = theme.ok_or_else(|| format!("Theme {} is unavailable.", choice.theme_id))?;
        let says = |error: ModeExportError| error.to_string();
        if let Some(mode) = &choice.theme_mode {
            theme.presentation_for_mode(mode).map_err(says)?;
        }
        let theme = self.resolved(theme.clone(), &choice).map_err(says)?;
        Ok(self.showing(theme, choice))
    }

    /// The look for a choice that was saved. What takes the place of a theme or a mode that is gone
    /// stands in the diagnostics.
    pub fn restored(
        &self,
        registry: &ThemeRegistry,
        choice: ThemeChoice,
    ) -> Result<Self, ModeExportError> {
        let theme = if choice.theme_id == self.own.id {
            self.resolved(self.own.clone(), &choice)?
        } else {
            Some(resolve_theme_choice_in(registry, &choice, self.wanted())?)
        };
        Ok(self.showing(theme, choice))
    }

    /// What the system says now.
    pub fn hear(&mut self, system: Preferences) -> Result<(), ModeExportError> {
        self.set_preferences(AppPreferences {
            system,
            ..self.preferences
        })
    }

    /// What the app fixes for itself from now on.
    pub fn choose(&mut self, choices: PreferenceChoices) -> Result<(), ModeExportError> {
        self.set_preferences(AppPreferences {
            choices,
            ..self.preferences
        })
    }

    /// Goes by other preferences. The theme stays the one that was chosen, whatever became of it in
    /// the library since. After an error it looks as before.
    pub fn set_preferences(&mut self, preferences: AppPreferences) -> Result<(), ModeExportError> {
        self.preferences = preferences;
        let theme = self.theme.as_ref().map_or(&self.own, |shown| &shown.theme);
        let mut theme = self.resolved(theme.clone(), &self.choice)?;
        if let (Some(before), Some(now)) = (&self.theme, &mut theme) {
            let is_missing = |one: &&_| matches!(one, ThemeChoiceDiagnostic::MissingTheme { .. });
            let missing = before.diagnostics.iter().filter(is_missing);
            now.diagnostics.splice(0..0, missing.cloned());
        }
        self.theme = theme;
        Ok(())
    }

    fn wanted(&self) -> SystemLook {
        system_look(self.preferences.now())
    }

    fn showing(&self, theme: Option<ResolvedThemeChoice>, choice: ThemeChoice) -> Self {
        Self {
            own: self.own.clone(),
            choice,
            preferences: self.preferences,
            theme,
        }
    }

    fn resolved(
        &self,
        theme: Theme,
        choice: &ThemeChoice,
    ) -> Result<Option<ResolvedThemeChoice>, ModeExportError> {
        let wanted = self.wanted();
        let is_as_drawn = theme.id == self.own.id
            && choice.theme_mode.is_none()
            && !choice.scheme_by_system
            && !wanted.high_contrast
            && !wanted.reduced_motion;
        if is_as_drawn {
            return Ok(None);
        }
        resolve_theme_in(theme, choice, wanted).map(Some)
    }
}

#[cfg(test)]
mod tests;
