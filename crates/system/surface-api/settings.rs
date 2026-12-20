use workbench::SettingsRef;

mod revisioned;
mod typed;
pub use typed::{SettingColor, SettingLength, SettingLengthUnit};
pub use revisioned::{
    CommittedSettingsWrite, RevisionedSettingSpec, RevisionedSettingsProvider,
    RevisionedSettingsSnapshot, RevisionedSettingsWriteRequest, RevisionedWriteOutcome,
    SettingsDomainRevision, SettingsOwnerIncarnation, SettingsRevisionDomain,
    SettingsRevisionGuard, SettingsStorageFailure, SettingsUnavailable, SettingsValidationFailure,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingScope {
    Process,
    Device,
    Persona,
    Application,
    SessionDataspace,
    ArtifactEntity,
    GovernedPlace,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingMovement {
    LocalOnly,
    PersonaSynced,
    TravelsWithArtifact,
    GovernedReplication,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingMutability {
    StartupOnly,
    Live,
    RestartRequired,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingSecurity {
    Ordinary,
    Private,
    SecretReference,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingValue {
    Boolean(bool),
    Integer(i64),
    Number(f64),
    Text(String),
    Color(SettingColor),
    Length(SettingLength),
    Unset,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingOption {
    pub value: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingControl {
    Toggle,
    Choice {
        options: Vec<SettingOption>,
    },
    Number {
        min: Option<f64>,
        max: Option<f64>,
        step: Option<f64>,
    },
    Text,
    Color,
    Length {
        min: Option<f64>,
        max: Option<f64>,
        step: Option<f64>,
        units: Vec<SettingLengthUnit>,
    },
}

impl SettingControl {
    #[must_use]
    pub fn admits(&self, value: &SettingValue) -> bool {
        match (self, value) {
            (Self::Toggle, SettingValue::Boolean(_)) | (Self::Text, SettingValue::Text(_)) => true,
            (Self::Choice { options }, SettingValue::Text(value)) => {
                options.iter().any(|option| option.value == *value)
            },
            (Self::Number { .. }, SettingValue::Integer(_)) => true,
            (Self::Number { .. }, SettingValue::Number(value)) => value.is_finite(),
            (Self::Color, SettingValue::Color(_) | SettingValue::Unset) => true,
            (Self::Length { .. }, SettingValue::Unset) => true,
            (
                Self::Length {
                    min, max, units, ..
                },
                SettingValue::Length(length),
            ) => {
                length.value.is_finite()
                    && min.is_none_or(|min| length.value >= min)
                    && max.is_none_or(|max| length.value <= max)
                    && (units.is_empty() || units.contains(&length.unit))
            },
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingSpec {
    pub id: String,
    pub label: String,
    pub scope: SettingScope,
    pub movement: SettingMovement,
    pub mutability: SettingMutability,
    pub security: SettingSecurity,
    pub control: SettingControl,
    pub value: SettingValue,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsProjection {
    pub reference: SettingsRef,
    pub specs: Vec<SettingSpec>,
}

impl SettingsProjection {
    pub fn resolve(
        provider: &dyn SettingsProvider,
        reference: &SettingsRef,
    ) -> Result<Self, SettingsError> {
        Ok(Self {
            reference: reference.clone(),
            specs: provider.describe(reference)?,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SettingsError {
    UnsupportedReference(SettingsRef),
    UnknownSetting(String),
    InvalidValue { setting_id: String, message: String },
    Storage(String),
}

pub trait SettingsProvider {
    fn describe(&self, reference: &SettingsRef) -> Result<Vec<SettingSpec>, SettingsError>;

    fn apply(
        &mut self,
        reference: &SettingsRef,
        setting_id: &str,
        value: SettingValue,
    ) -> Result<(), SettingsError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFERENCE: &str = "pelt/appearance";

    struct ToggleProvider {
        enabled: bool,
    }

    impl SettingsProvider for ToggleProvider {
        fn describe(&self, reference: &SettingsRef) -> Result<Vec<SettingSpec>, SettingsError> {
            if reference.0 != REFERENCE {
                return Err(SettingsError::UnsupportedReference(reference.clone()));
            }
            Ok(vec![SettingSpec {
                id: "chrome.enabled".into(),
                label: "Chrome enabled".into(),
                scope: SettingScope::Application,
                movement: SettingMovement::LocalOnly,
                mutability: SettingMutability::Live,
                security: SettingSecurity::Ordinary,
                control: SettingControl::Toggle,
                value: SettingValue::Boolean(self.enabled),
            }])
        }

        fn apply(
            &mut self,
            reference: &SettingsRef,
            setting_id: &str,
            value: SettingValue,
        ) -> Result<(), SettingsError> {
            if reference.0 != REFERENCE {
                return Err(SettingsError::UnsupportedReference(reference.clone()));
            }
            if setting_id != "chrome.enabled" {
                return Err(SettingsError::UnknownSetting(setting_id.into()));
            }
            match value {
                SettingValue::Boolean(enabled) => {
                    self.enabled = enabled;
                    Ok(())
                },
                other => Err(SettingsError::InvalidValue {
                    setting_id: setting_id.into(),
                    message: format!("expected Boolean, got {other:?}"),
                }),
            }
        }
    }

    #[test]
    fn provider_describes_axes_control_and_value() {
        let provider = ToggleProvider { enabled: true };
        let specs = provider.describe(&SettingsRef(REFERENCE.into())).unwrap();
        assert_eq!(specs[0].scope, SettingScope::Application);
        assert_eq!(specs[0].control, SettingControl::Toggle);
        assert_eq!(specs[0].value, SettingValue::Boolean(true));
    }

    #[test]
    fn provider_applies_a_typed_write_and_rejects_wrong_types() {
        let reference = SettingsRef(REFERENCE.into());
        let mut provider = ToggleProvider { enabled: false };
        provider
            .apply(&reference, "chrome.enabled", SettingValue::Boolean(true))
            .unwrap();
        assert_eq!(
            provider.describe(&reference).unwrap()[0].value,
            SettingValue::Boolean(true)
        );
        assert!(matches!(
            provider.apply(
                &reference,
                "chrome.enabled",
                SettingValue::Text("yes".into())
            ),
            Err(SettingsError::InvalidValue { .. })
        ));
    }

    #[test]
    fn projection_resolves_once_for_a_renderer() {
        let provider = ToggleProvider { enabled: true };
        let reference = SettingsRef(REFERENCE.into());
        let projection = SettingsProjection::resolve(&provider, &reference).unwrap();
        assert_eq!(projection.reference, reference);
        assert_eq!(projection.specs.len(), 1);
    }
}
