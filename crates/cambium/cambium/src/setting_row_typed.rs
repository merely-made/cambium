use surface_api::settings::{
    SettingColor, SettingControl, SettingLength, SettingLengthUnit, SettingValue,
};

pub(crate) const UNSET_HINT: &str = "Follows the theme";

pub(crate) fn is_typed(control: &SettingControl, value: &SettingValue) -> bool {
    matches!(
        (control, value),
        (
            SettingControl::Color,
            SettingValue::Color(_) | SettingValue::Unset
        ) | (
            SettingControl::Length { .. },
            SettingValue::Length(_) | SettingValue::Unset
        )
    )
}

pub(crate) fn typed_text(value: &SettingValue) -> String {
    match value {
        SettingValue::Color(color) => color.to_string(),
        SettingValue::Length(length) => length.to_string(),
        _ => String::new(),
    }
}

pub(crate) fn read_typed(control: &SettingControl, text: &str) -> Option<SettingValue> {
    if text.trim().is_empty() {
        return Some(SettingValue::Unset);
    }
    let value = match control {
        SettingControl::Color => SettingValue::Color(SettingColor::parse(text)?),
        SettingControl::Length { units, .. } => {
            let default_unit = units.first().copied().unwrap_or(SettingLengthUnit::Px);
            SettingValue::Length(SettingLength::parse(text, default_unit)?)
        },
        _ => return None,
    };
    control.admits(&value).then_some(value)
}

pub(crate) fn visible_value(value: &SettingValue) -> String {
    match value {
        SettingValue::Text(value) => value.clone(),
        SettingValue::Integer(value) => value.to_string(),
        SettingValue::Number(value) => value.to_string(),
        SettingValue::Boolean(value) => value.to_string(),
        SettingValue::Color(value) => value.to_string(),
        SettingValue::Length(value) => value.to_string(),
        SettingValue::Unset => "Not set".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn length(min: f64, max: f64, units: &[SettingLengthUnit]) -> SettingControl {
        SettingControl::Length {
            min: Some(min),
            max: Some(max),
            step: None,
            units: units.to_vec(),
        }
    }

    #[test]
    fn empty_text_is_unset_and_a_value_survives_its_own_text() {
        let colour = SettingValue::Color(SettingColor::opaque(0x17, 0x23, 0x2b));
        assert_eq!(read_typed(&SettingControl::Color, "  "), Some(SettingValue::Unset));
        assert_eq!(
            read_typed(&SettingControl::Color, &typed_text(&colour)),
            Some(colour)
        );
        assert_eq!(typed_text(&SettingValue::Unset), "");
        assert_eq!(visible_value(&SettingValue::Unset), "Not set");
    }

    #[test]
    fn a_length_takes_the_first_unit_and_keeps_to_its_range() {
        let control = length(0.0, 4.0, &[SettingLengthUnit::Rem, SettingLengthUnit::Px]);
        assert_eq!(
            read_typed(&control, "2"),
            Some(SettingValue::Length(SettingLength {
                value: 2.0,
                unit: SettingLengthUnit::Rem
            }))
        );
        assert_eq!(read_typed(&control, "5rem"), None, "over the range");
        assert_eq!(read_typed(&control, "2em"), None, "unit not offered");
        assert_eq!(read_typed(&control, "wide"), None);
        assert_eq!(read_typed(&SettingControl::Text, "2px"), None);
    }
}
