//! Checks what a window publishes against WCAG 2.2 and ARIA. `lint` asks whether it is a sound
//! tree, this asks whether people can use what is in it. The tree answers most rules. What it can't
//! say, such as contrast or where Tab stops, the host hands over as `Facts`. A rule whose facts are
//! missing is left out, and the report says so.
use std::collections::{HashMap, HashSet};
use std::fmt;

use accesskit::{Action, NodeId, Role, TreeId, TreeUpdate};

use crate::envelope::TreeAddress;

mod measured;
mod reading;
mod roles;
mod said;
#[cfg(test)]
mod tests;

use reading::Reading;

macro_rules! rules {
    ($($(#[$says:meta])* $name:ident $token:literal $source:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Rule {
            $($(#[$says])* $name,)*
        }

        impl Rule {
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            /// Its name in scripts and reports.
            pub const fn token(self) -> &'static str {
                match self {
                    $(Self::$name => $token,)*
                }
            }

            /// Where it is asked for. Numbers of ARIA's sections are those of the 1.3 draft.
            pub const fn source(self) -> &'static str {
                match self {
                    $(Self::$name => $source,)*
                }
            }
        }
    };
}

rules! {
    /// What can be used, and what ARIA wants named, has a name.
    Name "name" "WCAG 4.1.2",
    /// What can be used says what it is.
    Role "role" "WCAG 4.1.2",
    /// A name contains the words that are shown on the control.
    LabelInName "label-in-name" "WCAG 2.5.3",
    /// A name is on something whose role can have one.
    NameAllowed "name-allowed" "ARIA 5.2.8.3",
    /// A role has the states it can't do without.
    RequiredState "required-state" "ARIA 5.2.2",
    /// An item lies in its container.
    Parent "parent" "ARIA 5.2.7",
    /// A container holds its items and nothing else.
    Children "children" "ARIA 5.2.6",
    /// An id names something that is there, and a highlighted item lies in what its control opens.
    Reference "reference" "ARIA aria-activedescendant",
    /// A control holds no other control.
    NestedControl "nested-control" "ARIA 5.2.9",
    /// A list, a menu, a grid or a toolbar is one stop of the Tab key.
    TabStop "tab-stop" "ARIA patterns",
    /// What is offered can be done.
    Route "route" "Section 508 502.3.11",
    /// The focus is on something that is there, and inside the dialog on top.
    Focus "focus" "WCAG 2.4.3",
    /// What has the focus isn't hidden by something else.
    FocusCovered "focus-covered" "WCAG 2.4.11",
    /// What has the focus looks different from when it has not.
    FocusVisible "focus-visible" "WCAG 2.4.7",
    /// Text, edges and states stand out from what is behind them.
    Contrast "contrast" "WCAG 1.4.3 and 1.4.11",
    /// A state shows to someone who can't tell colours apart.
    StateVisible "state-visible" "WCAG 1.4.1",
    /// A target is 24 px wide and high, or has room around it.
    TargetSize "target-size" "WCAG 2.5.8",
    /// All of a control can be scrolled to, and a window that scrolls down doesn't scroll sideways.
    Reflow "reflow" "WCAG 1.4.10",
    /// Words can be read. Nothing cuts them off without saying so, and no others lie over them.
    Words "words" "WCAG 1.4.4 and 1.4.12",
    /// Words say which language they are in.
    Language "language" "WCAG 3.1.1",
    /// A window has one banner, one main part and one footer.
    Landmark "landmark" "ARIA banner, contentinfo and main",
}

impl Rule {
    pub fn from_token(token: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|rule| rule.token() == token)
    }
}

/// What the author wrote and the tree can't show, because it was mended or left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Written {
    /// A state that its role can't do without isn't written. The tree has the fallback.
    Missing(&'static str),
    /// This attribute names an id that nothing published has.
    Dangling { attribute: &'static str, id: String },
    /// A name on something whose role can't have one, so that nobody hears it.
    Unheard(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Text,
    /// From 24 px, or from 18.66 px when bold.
    LargeText,
    /// What shows where a control is, such as its edge or its fill.
    Edge,
    /// A sign that isn't words, such as an arrow or a tick.
    Mark,
    FocusMark,
}

/// How much something stands out from what is painted behind it, from 1 to 21.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contrast {
    pub of: Seen,
    pub ratio: f64,
}

/// How far a control in a state is from looking like one beside it that isn't in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StateLook {
    /// In words, such as "selected".
    pub state: &'static str,
    /// The contrast between the two where they differ the most, from 1 to 21. What is drawn on only
    /// one of them counts by how far it stands out.
    pub ratio: f64,
}

/// Where the pointer can use something, in px of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    /// At which position of the scroll bars it was looked at. Only what was looked at together can
    /// be close to it.
    pub view: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Whether its size doesn't count: it lies in a line of words, whose height decides its own,
    /// or it is partly out of view.
    pub is_exempt: bool,
    /// Whether this is only the part of it that is in view, so that its middle is somewhere else.
    pub is_cut: bool,
}

/// What keeps words from being read.
#[derive(Clone, Debug, PartialEq)]
pub enum Unread {
    /// So much of their width and height is out of view wherever everything is scrolled to, in px,
    /// and nothing says so.
    Cut([f64; 2]),
    /// These words are painted across them.
    Crossed(String),
}

/// What a host knows of its window beyond the tree. What stays `None` it hasn't looked at.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// Authored keys, for the report.
    pub keys: HashMap<TreeAddress, String>,
    /// The words painted in a control, without those its author marks as decoration.
    pub shown: Option<HashMap<TreeAddress, String>>,
    pub written: Option<Vec<(TreeAddress, Written)>>,
    /// Where Tab stops.
    pub tab_stops: Option<HashSet<TreeAddress>>,
    /// In words, where Tab stops and nothing is published.
    pub lost_stops: Vec<String>,
    /// What is offered and nothing takes.
    pub unrouted: Option<Vec<(TreeAddress, Action)>>,
    /// What would be hidden altogether if it had the focus, and by what.
    pub covered: Option<Vec<(TreeAddress, String)>>,
    /// What looks the same with the focus and without.
    pub unmarked: Option<Vec<TreeAddress>>,
    pub contrasts: Option<Vec<(TreeAddress, Contrast)>>,
    /// What is in a state and has one beside it to be told from.
    pub states: Option<Vec<(TreeAddress, StateLook)>>,
    /// The same one can be there once for each view that it is in.
    pub targets: Option<Vec<(TreeAddress, Target)>>,
    /// Controls that no scrolling brings into view, with how much of their width and height stays
    /// out of it, in px.
    pub cut_off: Option<Vec<(TreeAddress, [f64; 2])>>,
    /// What makes a window that scrolls down scroll sideways too, each with how far it reaches past
    /// the window's edge, in px.
    pub too_wide: Vec<(TreeAddress, f64)>,
    pub unread: Option<Vec<(TreeAddress, Unread)>>,
    /// Rules whose facts leave something out, such as the contrast of text over a picture.
    pub in_part: Vec<Rule>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: Rule,
    pub tree: TreeId,
    pub node: NodeId,
    pub key: Option<String>,
    pub role: Role,
    pub name: String,
    /// What is there instead, with its numbers.
    pub measured: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {:?}", self.rule.token(), self.role)?;
        if !self.name.is_empty() {
            write!(f, " {:?}", self.name)?;
        }
        if let Some(key) = &self.key {
            write!(f, " [key={key}]")?;
        }
        write!(f, " {} ({})", self.measured, self.rule.source())
    }
}

/// Which node a waiver is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Excused {
    At(TreeAddress),
    Key(String),
    Named(Role, String),
}

/// An exception to a rule for one node. Without a reason it excuses nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiver {
    pub rule: Rule,
    pub node: Excused,
    pub reason: String,
}

impl Waiver {
    pub fn new(rule: Rule, node: Excused, reason: impl Into<String>) -> Self {
        let reason = reason.into();
        Self { rule, node, reason }
    }

    fn excuses(&self, finding: &Finding) -> bool {
        self.rule == finding.rule
            && !self.reason.trim().is_empty()
            && match &self.node {
                Excused::At(address) => *address == (finding.tree, finding.node),
                Excused::Key(key) => finding.key.as_ref() == Some(key),
                Excused::Named(role, name) => *role == finding.role && *name == finding.name,
            }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    /// How many nodes were looked at.
    pub nodes: usize,
    /// In reading order.
    pub findings: Vec<Finding>,
    /// What a waiver excuses, with its reason.
    pub waived: Vec<(Finding, String)>,
    /// Waivers that excused nothing, because the fault has gone or they name something else.
    pub unused: Vec<Waiver>,
    /// Rules that weren't checked, or only in part, because the host has no facts for them.
    pub unchecked: Vec<Rule>,
}

impl fmt::Display for Report {
    /// What is left to do, one line each.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for finding in &self.findings {
            writeln!(f, "{finding}")?;
        }
        for waiver in &self.unused {
            let Waiver { rule, node, reason } = waiver;
            let rule = rule.token();
            writeln!(
                f,
                "{rule}: the waiver for {node:?} excuses nothing ({reason})"
            )?;
        }
        let unchecked = self.unchecked.iter().map(|rule| rule.token());
        let unchecked = unchecked.collect::<Vec<_>>().join(", ");
        if !unchecked.is_empty() {
            writeln!(f, "not checked, or only in part: {unchecked}")?;
        }
        Ok(())
    }
}

/// Checks a window, or only one `part` of it: a node with all that is in it. What isn't there has
/// no nodes in its report.
pub fn inspect(
    root: TreeId,
    trees: &[TreeUpdate],
    part: Option<TreeAddress>,
    facts: &Facts,
    waivers: &[Waiver],
) -> Report {
    let mut check = Check {
        reading: Reading::new(root, trees),
        facts,
        found: Vec::new(),
        unchecked: facts.in_part.clone(),
    };
    check.what_is_said();
    check.what_is_measured();
    let Check {
        reading,
        mut found,
        mut unchecked,
        ..
    } = check;
    let part = match part {
        None => 0..reading.len(),
        Some(part) => reading
            .place(part)
            .map_or(0..0, |at| at..reading.inside(at).end),
    };
    found.retain(|(at, _)| part.contains(at));
    found.sort_by_key(|(at, finding)| (*at, finding.rule));
    unchecked.sort_unstable();
    unchecked.dedup();
    let mut report = Report {
        nodes: part.len(),
        unchecked,
        ..Report::default()
    };
    let mut used = HashSet::new();
    for (_, finding) in found {
        match waivers.iter().position(|waiver| waiver.excuses(&finding)) {
            Some(waiver) => {
                used.insert(waiver);
                let reason = waivers[waiver].reason.clone();
                report.waived.push((finding, reason));
            },
            None => report.findings.push(finding),
        }
    }
    let unused = waivers.iter().enumerate();
    let unused = unused.filter(|(at, _)| !used.contains(at));
    report.unused = unused.map(|(_, waiver)| waiver.clone()).collect();
    report
}

struct Check<'a> {
    reading: Reading<'a>,
    facts: &'a Facts,
    /// Each with its place in reading order.
    found: Vec<(usize, Finding)>,
    unchecked: Vec<Rule>,
}

impl Check<'_> {
    fn find(&mut self, rule: Rule, at: usize, measured: impl Into<String>) {
        let (tree, node) = self.reading.address(at);
        let finding = Finding {
            rule,
            tree,
            node,
            key: self.facts.keys.get(&(tree, node)).cloned(),
            role: self.reading.role(at),
            name: self.reading.name(at),
            measured: measured.into(),
        };
        self.found.push((at, finding));
    }

    /// Finds what the host found, as far as it is published.
    fn find_at(&mut self, rule: Rule, address: TreeAddress, measured: impl Into<String>) {
        if let Some(at) = self.reading.place(address) {
            self.find(rule, at, measured);
        }
    }
}
