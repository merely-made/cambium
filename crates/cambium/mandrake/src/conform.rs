//! The steps that check a window against WCAG 2.2 and ARIA.
//!
//! `conforms` checks the window as it is then. What it finds fails the script. A fault that has to
//! stay is excused before that with `waive <rule> <control> because <reason>`, for the next
//! `conforms` only. A waiver that excuses nothing fails too, so that none outlives its fault.
use cambium_rootstock::conformance::{ConformanceReceipt, Excused, Report, Rule, Waiver};
use serde::Serialize;
use taproot::{AutomatableExt as _, Locator, SemanticTarget};

use crate::{Ctx, Product, probe::Probe};

#[derive(Default)]
pub(crate) struct Conformance {
    waivers: Vec<Waiver>,
    asked: Option<ConformanceReceipt>,
    pub(crate) checks: Vec<Checked>,
}

/// One check, as the receipt has it.
#[derive(Serialize)]
pub(crate) struct Checked {
    nodes: usize,
    findings: Vec<String>,
    waived: Vec<String>,
    unchecked: Vec<&'static str>,
}

impl Checked {
    fn of(report: &Report) -> Self {
        let waived = report.waived.iter();
        Self {
            nodes: report.nodes,
            findings: report.findings.iter().map(ToString::to_string).collect(),
            waived: waived
                .map(|(finding, reason)| format!("{finding}: {reason}"))
                .collect(),
            unchecked: report.unchecked.iter().map(|rule| rule.token()).collect(),
        }
    }

    pub(crate) fn line(&self) -> String {
        let Self {
            nodes,
            findings,
            waived,
            unchecked,
        } = self;
        let mut line = format!(
            "conforms: {nodes} nodes, {} faults, {} waived",
            findings.len(),
            waived.len()
        );
        if !unchecked.is_empty() {
            line += &format!(", not all checked: {}", unchecked.join(" "));
        }
        line
    }
}

impl Conformance {
    /// Takes in the answer to a `conforms`. False as long as there is none.
    pub(crate) fn settle(&mut self, errors: &mut Vec<String>) -> bool {
        let Some(asked) = &self.asked else {
            return true;
        };
        let Some(report) = asked.take() else {
            return false;
        };
        self.asked = None;
        let faults = report.findings.iter().map(ToString::to_string);
        errors.extend(faults.map(|fault| format!("conforms: {fault}")));
        let unused = report.unused.iter();
        errors.extend(unused.map(|waiver| {
            let Waiver { rule, reason, .. } = waiver;
            format!("waive {}: it excuses nothing ({reason})", rule.token())
        }));
        self.checks.push(Checked::of(&report));
        true
    }

    fn ask<P: Product>(&mut self, ctx: &mut Ctx<'_, P>) {
        self.asked = Some(ctx.check_conformance(std::mem::take(&mut self.waivers)));
    }
}

/// Does a step of this kind, or gives back None for any other.
pub(crate) fn step<P: Product>(
    probe: &mut Probe<'_, '_, P>,
    line: &str,
) -> Option<Result<(), String>> {
    if line == "conforms" {
        probe.lane.conformance.ask::<P>(probe.ctx);
        return Some(Ok(()));
    }
    let rest = line.strip_prefix("waive ")?;
    let waiver = read(rest).and_then(|(rule, locator, reason)| {
        let control = probe.find(&locator)?;
        let published = probe.ctx.semantic_projection();
        let address = published.and_then(|published| match control.target {
            SemanticTarget::Dom(node) => published.address_of(node),
            SemanticTarget::Contributed(id) => Some(published.address(id)),
        });
        let address = address.ok_or_else(|| format!("{} has gone", control.said))?;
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
