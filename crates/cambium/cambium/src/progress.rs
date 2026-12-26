//! How far something is that takes a while, and how much there is of something.
use crate::pod::GenetElement;
use crate::value_range::number;
use crate::{El, GenetCtx, StatusSeverity, ValueRange, ValueText, View, el, part, with_ids};

/// Something that takes a while.
#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub label: String,
    /// How much of `whole` is done, or `None` while nobody can tell.
    pub done: Option<f64>,
    pub whole: f64,
    /// Says how much is done in other words than a percentage, such as "3 of 10 files".
    pub text: Option<String>,
    /// Screen readers speak this whenever it changes, so an app sets it at the end and at few
    /// points before.
    pub status: Option<String>,
    /// Only the bar, where the label and the amount have no room. Screen readers still speak both.
    pub bare: bool,
}

impl Progress {
    pub fn new(label: impl Into<String>, done: Option<f64>, whole: f64) -> Self {
        Self {
            label: label.into(),
            done,
            whole,
            text: None,
            status: None,
            bare: false,
        }
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    #[must_use]
    pub fn with_status(mut self, status: Option<impl Into<String>>) -> Self {
        self.status = status.map(Into::into);
        self
    }

    #[must_use]
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    fn range(&self) -> ValueRange {
        ValueRange::new(0.0, self.whole)
    }

    /// What is done, as far as that is a number.
    fn known(&self) -> Option<f64> {
        let done = self.done.filter(|done| done.is_finite())?;
        (self.whole > 0.0 && self.whole.is_finite()).then(|| done.clamp(0.0, self.whole))
    }

    /// 100% only once everything is done.
    fn percent(&self) -> Option<String> {
        let part = self.range().fraction(self.known()?);
        Some(format!("{:.0}%", (part * 100.0).floor()))
    }
}

/// A gauge has parts of a scale that mean something, such as "High" from 80 on.
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    pub from: f64,
    pub name: String,
    pub severity: StatusSeverity,
}

impl Band {
    pub fn new(from: f64, name: impl Into<String>, severity: StatusSeverity) -> Self {
        Self {
            from,
            name: name.into(),
            severity,
        }
    }
}

/// How much there is of something that goes up and down, as of disk space.
#[derive(Clone, Debug, PartialEq)]
pub struct Meter {
    pub label: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    /// How the value is said.
    pub text: ValueText,
    /// What the value means, in ascending order.
    pub bands: Vec<Band>,
    /// Only the gauge, where the label and the value have no room. Screen readers still speak both.
    pub bare: bool,
}

impl Meter {
    pub fn new(label: impl Into<String>, value: f64, min: f64, max: f64) -> Self {
        Self {
            label: label.into(),
            value,
            min,
            max,
            text: ValueText::Percent,
            bands: Vec::new(),
            bare: false,
        }
    }

    #[must_use]
    pub fn with_text(mut self, text: ValueText) -> Self {
        self.text = text;
        self
    }

    #[must_use]
    pub fn with_bands(mut self, bands: impl IntoIterator<Item = Band>) -> Self {
        self.bands = bands.into_iter().collect();
        self
    }

    #[must_use]
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    fn band(&self) -> Option<&Band> {
        self.bands.iter().rev().find(|band| band.from <= self.value)
    }
}

/// What the two have in common: a bar that is filled so far, with a label and an amount above it.
struct Filled {
    role: &'static str,
    label: String,
    amount: Option<String>,
    fraction: Option<f64>,
    severity: StatusSeverity,
    bare: bool,
}

impl Filled {
    fn bar<State: 'static, Action: 'static>(
        &self,
    ) -> El<Option<El<(), State, Action>>, State, Action> {
        let filled = match self.fraction {
            Some(fraction) => format!("width:{}%", number((fraction * 1e4).round() / 1e2)),
            None => String::new(),
        };
        let filled = el::<_, State, Action>("div", ())
            .attr("class", "progress-filled")
            .attr("style", filled);
        let bar = el::<_, State, Action>("div", Some(filled))
            .attr("role", self.role)
            .attr("class", "progress-bar")
            .attr("data-severity", self.severity.token())
            .attr(
                "data-amount",
                if self.fraction.is_some() {
                    "known"
                } else {
                    "unknown"
                },
            );
        if self.bare {
            bar.attr("aria-label", self.label.clone())
        } else {
            bar.attr("aria-labelledby", part("label"))
        }
    }

    fn view<State: 'static, Action: 'static>(
        self,
        bar: El<Option<El<(), State, Action>>, State, Action>,
        status: Option<El<String, State, Action>>,
    ) -> impl View<State, Action, GenetCtx, Element = GenetElement> + use<State, Action> {
        let words = (!self.bare).then(|| {
            let label = el::<_, State, Action>("span", self.label)
                .attr("class", "progress-label")
                .attr("id", part("label"));
            // The bar itself says this too.
            let amount = self.amount.map(|amount| {
                el::<_, State, Action>("span", amount)
                    .attr("class", "progress-amount")
                    .attr("aria-hidden", "true")
            });
            el::<_, State, Action>("div", (label, amount)).attr("class", "progress-words")
        });
        with_ids(el("div", (words, bar, status)).attr("class", "progress"))
    }
}

fn bounds<Seq, State: 'static, Action: 'static>(
    bar: El<Seq, State, Action>,
    min: f64,
    max: f64,
) -> El<Seq, State, Action> {
    bar.attr("aria-valuemin", number(min))
        .attr("aria-valuemax", number(max))
}

/// A bar that fills up. While nobody can tell how much is done, it moves instead.
pub fn progress_bar<State: 'static, Action: 'static>(
    progress: &Progress,
) -> impl View<State, Action, GenetCtx, Element = GenetElement> + use<State, Action> {
    let known = progress.known();
    let filled = Filled {
        role: "progressbar",
        label: progress.label.clone(),
        amount: progress.text.clone().or_else(|| progress.percent()),
        fraction: known.map(|done| progress.range().fraction(done)),
        severity: StatusSeverity::Quiet,
        bare: progress.bare,
    };
    let mut bar = filled.bar();
    if let Some(done) = known {
        bar = bounds(bar, 0.0, progress.whole).attr("aria-valuenow", number(done));
    }
    if let Some(amount) = &filled.amount {
        bar = bar.attr("aria-valuetext", amount.clone());
    }
    let status = progress.status.clone().unwrap_or_default();
    let status = el("div", status)
        .attr("role", "status")
        .attr("class", "progress-status");
    filled.view(bar, Some(status))
}

/// A gauge that says in words what its value means, since its colour alone would not reach
/// everyone.
pub fn meter<State: 'static, Action: 'static>(
    meter: &Meter,
) -> impl View<State, Action, GenetCtx, Element = GenetElement> + use<State, Action> {
    let range = ValueRange::new(meter.min, meter.max);
    let value = meter.value.max(meter.min).min(meter.max);
    let mut amount = meter.text.say(&range, value);
    let band = meter.band();
    if let Some(band) = band.filter(|band| !band.name.is_empty()) {
        amount = format!("{amount}, {}", band.name);
    }
    let filled = Filled {
        role: "meter",
        label: meter.label.clone(),
        amount: Some(amount.clone()),
        fraction: Some(range.fraction(value)),
        severity: band.map(|band| band.severity).unwrap_or_default(),
        bare: meter.bare,
    };
    let bar = bounds(filled.bar(), meter.min, meter.max)
        .attr("aria-valuenow", number(value))
        .attr("aria-valuetext", amount);
    filled.view(bar, None)
}

#[cfg(test)]
mod tests;
