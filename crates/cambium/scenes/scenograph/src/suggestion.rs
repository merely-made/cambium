use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuggestionMark {
    Dot,
    Ring,
    Glyph,
    #[default]
    Face,
    Word,
}

impl SuggestionMark {
    pub fn id(self) -> &'static str {
        match self {
            Self::Dot => "dot",
            Self::Ring => "ring",
            Self::Glyph => "glyph",
            Self::Face => "face",
            Self::Word => "word",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SuggestionSettings {
    pub on: bool,
    pub at_once: u32,
    pub tracked: u32,
    pub mark: SuggestionMark,
    pub sources: Vec<String>,
}

impl Default for SuggestionSettings {
    fn default() -> Self {
        Self {
            on: false,
            at_once: 6,
            tracked: 1000,
            mark: SuggestionMark::Face,
            sources: Vec::new(),
        }
    }
}

impl SuggestionSettings {
    pub fn for_host(host: &str) -> Self {
        let (at_once, tracked, mark) = match host {
            "graphshell" => (8, 2000, SuggestionMark::Face),
            "turnstone" => (6, 5000, SuggestionMark::Face),
            "woodshed" => (5, 500, SuggestionMark::Word),
            "knot" => (6, 1000, SuggestionMark::Word),
            "signalman" => (10, 300, SuggestionMark::Glyph),
            "djinn" => (4, 200, SuggestionMark::Ring),
            "distillery" => (4, 1000, SuggestionMark::Ring),
            _ => return Self::default(),
        };
        Self {
            at_once,
            tracked,
            mark,
            ..Self::default()
        }
    }

    pub fn budget(&self, tracked_now: usize, plate_fill: f32) -> usize {
        if !self.on || self.tracked == 0 {
            return 0;
        }
        let tracked = self.tracked as f32;
        let taper_from = tracked * 0.9;
        let now = tracked_now as f32;
        let taper = if now <= taper_from {
            1.0
        } else {
            ((tracked - now) / (tracked - taper_from)).max(0.0)
        };
        let room = 1.0 - plate_fill.clamp(0.0, 1.0);
        (self.at_once as f32 * taper * room).round() as usize
    }

    pub fn admit<K>(
        &self,
        candidates: impl IntoIterator<Item = (K, String)>,
        tracked_now: usize,
        plate_fill: f32,
    ) -> Vec<K> {
        let budget = self.budget(tracked_now, plate_fill);
        candidates
            .into_iter()
            .filter(|(_, source)| self.sources.is_empty() || self.sources.contains(source))
            .take(budget)
            .map(|(key, _)| key)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(at_once: u32, tracked: u32) -> SuggestionSettings {
        SuggestionSettings {
            on: true,
            at_once,
            tracked,
            ..SuggestionSettings::default()
        }
    }

    #[test]
    fn off_by_default_for_every_host() {
        for host in [
            "graphshell",
            "turnstone",
            "woodshed",
            "knot",
            "signalman",
            "djinn",
            "distillery",
            "other",
        ] {
            let settings = SuggestionSettings::for_host(host);
            assert!(!settings.on, "{host}");
            assert_eq!(settings.budget(0, 0.0), 0);
        }
        assert_eq!(
            SuggestionSettings::for_host("signalman").mark,
            SuggestionMark::Glyph
        );
    }

    #[test]
    fn suggestions_taper_over_the_last_tenth_and_as_the_plate_fills() {
        let settings = on(10, 1000);
        assert_eq!(settings.budget(100, 0.0), 10);
        assert_eq!(settings.budget(900, 0.0), 10);
        assert_eq!(settings.budget(950, 0.0), 5);
        assert_eq!(settings.budget(1000, 0.0), 0);
        assert_eq!(
            settings.budget(4000, 0.0),
            0,
            "content past the number is never limited; suggestions are"
        );
        assert_eq!(settings.budget(100, 0.5), 5);
        assert_eq!(settings.budget(100, 1.0), 0);
    }

    #[test]
    fn admit_keeps_order_within_budget_and_sources() {
        let mut settings = on(2, 100);
        let offers = || {
            vec![
                ("a", "web".to_string()),
                ("b", "mesh".to_string()),
                ("c", "web".to_string()),
            ]
        };
        assert_eq!(settings.admit(offers(), 0, 0.0), ["a", "b"]);
        settings.sources = vec!["web".into()];
        assert_eq!(settings.admit(offers(), 0, 0.0), ["a", "c"]);
    }

    #[test]
    fn settings_round_trip_and_fill_missing_fields() {
        let settings = on(3, 200);
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(
            serde_json::from_str::<SuggestionSettings>(&json).unwrap(),
            settings
        );
        let sparse: SuggestionSettings =
            serde_json::from_str(r#"{"on":true,"mark":"ring"}"#).unwrap();
        assert_eq!(
            (sparse.on, sparse.mark, sparse.at_once),
            (true, SuggestionMark::Ring, 6)
        );
    }
}
