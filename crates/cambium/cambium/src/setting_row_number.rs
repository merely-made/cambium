//! The slider of a setting that is a number.
use surface_api::settings::SettingControl;

use crate::slider::track_with_thumb;
use crate::value_range::number;
use crate::value_track::ValueTrack;
use crate::{GenetCtx, GenetElement, Orientation, ValueRange, View};

/// What a number setting takes. Where it names no upper bound, that is one above the lower.
pub(crate) fn number_range(control: &SettingControl, whole: bool) -> ValueRange {
    let (min, max, step) = match control {
        SettingControl::Number { min, max, step } => (*min, *max, *step),
        _ => (None, None, None),
    };
    let min = min.unwrap_or(0.0);
    let max = max
        .filter(|max| max.is_finite() && *max > min)
        .unwrap_or(min + 1.0);
    let step = step
        .filter(|step| step.is_finite() && *step > 0.0)
        .or(whole.then_some(1.0));
    let small = step.unwrap_or((max - min) / 100.0);
    ValueRange {
        snaps: step.is_some(),
        ..ValueRange::new(min, max).with_steps(small, (small * 5.0).max((max - min) / 10.0))
    }
}

pub(crate) fn number_slider(
    range: ValueRange,
    value: f64,
    label: String,
) -> impl View<f64, (), GenetCtx, Element = GenetElement> {
    let value = range.fit(value).unwrap_or(range.min);
    let track = ValueTrack {
        range,
        value,
        text: number(value),
        label,
        orientation: Orientation::Horizontal,
        disabled: false,
    };
    track_with_thumb(track, |held: &mut f64, value| *held = value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_goes_in_its_own_steps() {
        let number = |min, max, step| SettingControl::Number { min, max, step };
        let zoom = number_range(&number(Some(0.5), Some(3.0), Some(0.05)), false);
        assert_eq!((zoom.step, zoom.page), (0.05, 0.25));
        assert_eq!(zoom.fit(1.37), Some(1.35));
        let free = number_range(&number(Some(0.0), Some(4.0), None), false);
        assert_eq!((free.step, free.page), (0.04, 0.4));
        assert_eq!(free.fit(1.2345), Some(1.2345));
        let whole = number_range(&number(Some(0.0), Some(4.0), None), true);
        assert_eq!(whole.fit(1.2345), Some(1.0));
    }
}
