//! A history for a person to read: how much is kept, what was done, and what came of it. Reading
//! does nothing again of what it tells of.
use super::*;
use crate::{ElementView, Keyed, button, el, focusable, part, with_ids};

/// What a person asks of the history that they read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryAct {
    Arm,
    Disarm,
    Clear,
}

impl crate::Action for HistoryAct {}

/// What the view says, which an app can say in another language.
#[derive(Clone, Debug)]
pub struct HistoryWords {
    pub title: String,
    pub arm: String,
    pub disarm: String,
    pub clear: String,
    /// Shows for as long as details are kept.
    pub detailed: String,
    pub empty: String,
    pub columns: [String; 7],
    /// How much is kept, and where.
    pub scope: fn(HistoryLimits) -> String,
    /// How many records had to go, and how much never had one.
    pub missing: fn(u64, u64) -> String,
    /// What a record says in each column.
    pub cells: fn(&InteractionRecord) -> [String; 7],
}

impl Default for HistoryWords {
    fn default() -> Self {
        Self {
            title: "Interaction history".into(),
            arm: "Keep details".into(),
            disarm: "Stop keeping details".into(),
            clear: "Clear".into(),
            detailed: "Details are being kept: where the pointer is, each of its moves, and the \
                letters of shortcuts."
                .into(),
            empty: "Nothing yet.".into(),
            columns: ["At", "Took", "From", "What", "On", "Result", "Frame"].map(String::from),
            scope,
            missing,
            cells,
        }
    }
}

fn scope(limits: HistoryLimits) -> String {
    if !limits.keeps_any() {
        return "No history is kept.".into();
    }
    let time = match limits.seconds {
        60 => "minute".into(),
        seconds if seconds % 60 == 0 => format!("{} minutes", seconds / 60),
        seconds => format!("{seconds} seconds"),
    };
    format!(
        "The last {} steps of the last {time}, in this window only. Nothing that was typed is in it.",
        limits.records
    )
}

fn missing(evicted: u64, left_out: u64) -> String {
    let steps = match evicted {
        1 => "1 older step is gone".to_owned(),
        steps => format!("{steps} older steps are gone"),
    };
    let moves = match left_out {
        1 => "1 move or key was left out".to_owned(),
        moves => format!("{moves} moves and keys were left out"),
    };
    format!("{steps}. {moves}.")
}

fn cells(record: &InteractionRecord) -> [String; 7] {
    [
        format!("{:.2} s", record.since_start.as_secs_f64()),
        format!("{:.1} ms", record.took.as_secs_f64() * 1_000.0),
        record.route.to_string(),
        words::what(record),
        record
            .target
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default(),
        record.outcome.to_string(),
        record
            .frame
            .map(|frame| frame.to_string())
            .unwrap_or_default(),
    ]
}

/// Shows a history, the newest first. An app shows a copy: it takes one in a hook when
/// [`History::revision`] has moved, and hands what `handler` hears to [`History::act`] there.
pub fn history_view<State, Action, OA, F>(
    history: &History,
    words: &HistoryWords,
    handler: F,
) -> impl ElementView<State, Action> + use<State, Action, OA, F>
where
    State: 'static,
    Action: 'static,
    OA: crate::OptionalAction<Action> + 'static,
    F: Fn(&mut State, HistoryAct) -> OA + Clone + 'static,
{
    let ask = |label: &str, act| {
        let handler = handler.clone();
        button(label.to_owned(), move |state: &mut State, _| {
            handler(state, act)
        })
    };
    let arm = match history.is_armed() {
        true => ask(&words.disarm, HistoryAct::Disarm),
        false => ask(&words.arm, HistoryAct::Arm).disabled(!history.is_on()),
    };
    let is_empty = history.records().len() == 0;
    let nothing = is_empty && history.evicted() == 0 && history.left_out() == 0;
    let clear = ask(&words.clear, HistoryAct::Clear).disabled(nothing);
    let buttons = el::<_, State, Action>("div", (arm, clear)).attr("class", "history-buttons");

    let detailed = history.is_armed().then(|| {
        el::<_, State, Action>("span", words.detailed.clone()).attr("class", "history-detailed")
    });
    let detailed = el::<_, State, Action>("div", detailed).attr("role", "status");
    let line = |text: String| el::<_, State, Action>("p", text).attr("class", "history-line");
    let missing = line((words.missing)(history.evicted(), history.left_out()));

    let heads = words
        .columns
        .iter()
        .map(|column| el::<_, State, Action>("th", column.clone()).attr("scope", "col"));
    let rows = history.records().rev().map(|record| {
        let cells = (words.cells)(record).map(|cell| el::<_, State, Action>("td", cell));
        let row = el::<_, State, Action>("tr", Vec::from(cells));
        (record.sequence, row)
    });
    let rows: Keyed<_, _> = rows.collect();
    let table = el::<_, State, Action>(
        "table",
        (
            el::<_, State, Action>(
                "thead",
                el::<_, State, Action>("tr", heads.collect::<Vec<_>>()),
            ),
            el::<_, State, Action>("tbody", rows),
        ),
    )
    .attr("aria-labelledby", part("title"));
    // The keys scroll it, so it has to be able to take the focus.
    let records = (!is_empty).then(|| {
        focusable(
            el::<_, State, Action>("div", table)
                .attr("class", "history-records")
                .attr("role", "group")
                .attr("aria-labelledby", part("title")),
        )
    });
    with_ids(
        el::<_, State, Action>(
            "section",
            (
                el::<_, State, Action>("h2", words.title.clone())
                    .attr("class", "history-title")
                    .attr("id", part("title")),
                line((words.scope)(history.limits())),
                buttons,
                detailed,
                is_empty.then(|| line(words.empty.clone())),
                records,
                missing,
            ),
        )
        .attr("class", "history")
        .attr("aria-labelledby", part("title")),
    )
}

#[cfg(test)]
mod tests;
