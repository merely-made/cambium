//! The steps that check a window against WCAG 2.2 and ARIA.
//!
//! `conforms` checks the window as it is then, and `conforms in <control>` only that control with
//! what is in it, such as a dialog that has opened. What it finds fails the script. A fault that
//! has to stay is excused before that with `waive <rule> <control> because <reason>`, for the next
//! `conforms` only. A waiver that excuses nothing fails too, so that none outlives its fault.
//!
//! With `MANDRAKE_SURVEY=1` the window is checked at every `capture` as well. What that finds only
//! goes into the receipt, so any script of an app can tell how its windows stand.
use cambium_rootstock::conformance::{
    ConformanceReceipt, Excused, Report, Rule, TreeAddress, Waiver,
};
use serde::Serialize;
use taproot::{AutomatableExt as _, Locator, SemanticTarget};

use crate::{Ctx, Product, probe::Probe};

#[derive(Default)]
pub(crate) struct Conformance {
    waivers: Vec<Waiver>,
    asked: Option<Asked>,
    pub(crate) checks: Vec<Checked>,
    pub(crate) surveys: bool,
}

/// A step that waits for its answer.
struct Asked {
    step: String,
    receipt: ConformanceReceipt,
    /// Whether what it finds fails the script.
    is_strict: bool,
}

/// One check, as the receipt has it.
#[derive(Serialize)]
pub(crate) struct Checked {
    step: String,
    nodes: usize,
    findings: Vec<String>,
    waived: Vec<String>,
    unchecked: Vec<&'static str>,
    /// What a strict check finds stands among the errors of the script.
    #[serde(skip)]
    is_strict: bool,
}

impl Checked {
    fn of(step: String, is_strict: bool, report: &Report) -> Self {
        let waived = report.waived.iter();
        Self {
            step,
            is_strict,
            nodes: report.nodes,
            findings: report.findings.iter().map(ToString::to_string).collect(),
            waived: waived
                .map(|(finding, reason)| format!("{finding}: {reason}"))
                .collect(),
            unchecked: report.unchecked.iter().map(|rule| rule.token()).collect(),
        }
    }

    pub(crate) fn lines(&self) -> Vec<String> {
        let Self {
            step,
            nodes,
            findings,
            waived,
            unchecked,
            is_strict,
        } = self;
        let mut line = format!(
            "{step}: {nodes} nodes, {} faults, {} waived",
            findings.len(),
            waived.len()
        );
        if !unchecked.is_empty() {
            line += &format!(", not all checked: {}", unchecked.join(" "));
        }
        let mut lines = vec![line];
        if !is_strict {
            lines.extend(findings.iter().map(|finding| format!("{step}: {finding}")));
        }
        lines
    }
}

impl Conformance {
    pub(crate) fn from_env() -> Self {
        let surveys = std::env::var_os("MANDRAKE_SURVEY").is_some_and(|value| value == "1");
        Self {
            surveys,
            ..Self::default()
        }
    }

    /// Takes in the answer to a check. False as long as there is none.
    pub(crate) fn settle(&mut self, errors: &mut Vec<String>) -> bool {
        let Some(asked) = self.asked.take() else {
            return true;
        };
        let Some(report) = asked.receipt.take() else {
            self.asked = Some(asked);
            return false;
        };
        let step = asked.step;
        if !asked.is_strict {
            self.checks.push(Checked::of(step, false, &report));
            return true;
        }
        if report.nodes == 0 {
            errors.push(format!("{step}: it has gone"));
        }
        let faults = report.findings.iter().map(ToString::to_string);
        errors.extend(faults.map(|fault| format!("{step}: {fault}")));
        let unused = report.unused.iter();
        errors.extend(unused.map(|waiver| {
            let Waiver { rule, reason, .. } = waiver;
            format!("waive {}: it excuses nothing ({reason})", rule.token())
        }));
        self.checks.push(Checked::of(step, true, &report));
        true
    }

    fn ask<P: Product>(&mut self, ctx: &mut Ctx<'_, P>, step: &str, part: Option<TreeAddress>) {
        let waivers = std::mem::take(&mut self.waivers);
        self.asked = Some(Asked {
            step: step.to_owned(),
            receipt: ctx.check_conformance(part, waivers),
            is_strict: true,
        });
    }

    /// Checks the window that a script takes a picture of, if that was asked for.
    pub(crate) fn survey<P: Product>(&mut self, ctx: &mut Ctx<'_, P>, picture: &str) {
        if self.surveys {
            self.asked = Some(Asked {
                step: format!("capture {picture}"),
                receipt: ctx.check_conformance(None, Vec::new()),
                is_strict: false,
            });
        }
    }
}

/// Does a step of this kind, or gives back None for any other.
pub(crate) fn step<P: Product>(
    probe: &mut Probe<'_, '_, P>,
    line: &str,
) -> Option<Result<(), String>> {
    if line == "conforms" {
        probe.lane.conformance.ask::<P>(probe.ctx, line, None);
        return Some(Ok(()));
    }
    if let Some(rest) = line.strip_prefix("conforms in ") {
        let part = Locator::parse(rest).and_then(|(locator, rest)| match rest.trim() {
            "" => address(probe, &locator),
            rest => Err(format!("{rest:?} is too much")),
        });
        let ask = |part| probe.lane.conformance.ask::<P>(probe.ctx, line, Some(part));
        return Some(part.map(ask).map_err(|why| format!("{line}: {why}")));
    }
    let rest = line.strip_prefix("waive ")?;
    let waiver = read(rest).and_then(|(rule, locator, reason)| {
        let address = address(probe, &locator)?;
        Ok(Waiver::new(rule, Excused::At(address), reason))
    });
    Some(match waiver {
        Ok(waiver) => {
            probe.lane.conformance.waivers.push(waiver);
            Ok(())
        },
        Err(why) => Err(format!("waive {rest}: {why}")),
    })
}

fn address<P: Product>(
    probe: &mut Probe<'_, '_, P>,
    locator: &Locator,
) -> Result<TreeAddress, String> {
    let control = probe.find(locator)?;
    let published = probe.ctx.semantic_projection();
    let address = published.and_then(|published| match control.target {
        SemanticTarget::Dom(node) => published.address_of(node),
        SemanticTarget::Contributed(id) => Some(published.address(id)),
    });
    address.ok_or_else(|| format!("{} has gone", control.said))
}

fn read(rest: &str) -> Result<(Rule, Locator, &str), String> {
    let (token, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    let rule = Rule::from_token(token).ok_or_else(|| {
        let known: Vec<_> = Rule::ALL.iter().map(|rule| rule.token()).collect();
        format!("{token:?} is no rule; there is {}", known.join(", "))
    })?;
    let (locator, rest) = Locator::parse(rest)?;
    let reason = rest.trim().strip_prefix("because ").map(str::trim);
    match reason {
        Some(reason) if !reason.is_empty() => Ok((rule, locator, reason)),
        _ => Err("it wants `because` and a reason after the control".into()),
    }
}

#[cfg(test)]
#[path = "conform_tests.rs"]
mod tests;
