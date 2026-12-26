//! A history in words, for a trace and for a view of it.
use std::fmt::{self, Display, Formatter};

use super::*;

impl Display for Route {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Pointer => "pointer",
            Self::Keyboard => "keyboard",
            Self::Composition => "input method",
            Self::Assistive => "assistive",
            Self::Script => "script",
        })
    }
}

fn button(button: PointerButton) -> &'static str {
    match button {
        PointerButton::Primary => "",
        PointerButton::Secondary => " secondary",
        PointerButton::Auxiliary => " middle",
    }
}

fn again(times: u32) -> String {
    if times > 1 {
        format!(" x{times}")
    } else {
        String::new()
    }
}

fn held(modifiers: Modifiers) -> String {
    let names = [
        (modifiers.ctrl, "Ctrl+"),
        (modifiers.alt, "Alt+"),
        (modifiers.shift, "Shift+"),
        (modifiers.meta, "Meta+"),
    ];
    let names = names.into_iter().filter(|(is_held, _)| *is_held);
    names.map(|(_, name)| name).collect()
}

fn letters(letters: Option<u32>) -> String {
    match letters {
        Some(1) => " 1 letter".into(),
        Some(letters) => format!(" {letters} letters"),
        None => " in secret".into(),
    }
}

impl Display for Step {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Press { button: of, count } => {
                write!(f, "press{}{}", button(of), again(count.into()))
            },
            Self::Click { button: of, count } => {
                write!(f, "click{}{}", button(of), again(count.into()))
            },
            Self::Release(of) => write!(f, "release{}", button(of)),
            Self::Drag { moves } => write!(f, "drag{}", again(moves)),
            Self::Move { moves } => write!(f, "move{}", again(moves)),
            Self::Wheel { turns } => write!(f, "wheel{}", again(turns)),
            Self::Cancel => f.write_str("cancel"),
            Self::Key {
                key,
                modifiers,
                times,
            } => write!(f, "{}{key:?}{}", held(modifiers), again(times)),
            Self::Shortcut { modifiers, times } => {
                write!(f, "{}letter{}", held(modifiers), again(times))
            },
            Self::Typing { letters: typed } => write!(f, "type{}", letters(typed)),
            Self::Composing { letters: typed } => write!(f, "compose{}", letters(typed)),
            Self::Selecting => f.write_str("select text"),
            Self::Clipboard(command) => f.write_str(match command {
                ClipboardCommand::Copy => "copy",
                ClipboardCommand::Cut => "cut",
                ClipboardCommand::Paste => "paste",
            }),
            Self::Ask(request) => write!(f, "ask for {request}"),
        }
    }
}

impl Display for Request {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Click => "click",
            Self::Focus => "focus",
            Self::Increment => "increment",
            Self::Decrement => "decrement",
            Self::Expand => "expand",
            Self::Collapse => "collapse",
            Self::SetValue => "value",
            Self::SetText => "text",
            Self::ReplaceText => "text in place of the selection",
            Self::Select => "selection",
            Self::Scroll => "scroll",
            Self::ContextMenu => "context menu",
        })
    }
}

impl Display for Outcome {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Handled(by) => write!(f, "handled by {by}"),
            Self::Unchanged => f.write_str("nothing changed"),
            Self::Unhandled => f.write_str("not handled"),
            Self::Rejected(stop) => write!(f, "stopped, {stop}"),
            Self::Cancelled => f.write_str("cancelled"),
        }
    }
}

impl Display for By {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::View => "the view",
            Self::Leaf => "a leaf",
            Self::Producer => "a producer",
            Self::App => "the app",
            Self::ContextMenu => "a context menu",
            Self::Scrollbar => "a scroll bar",
            Self::Scrolling => "scrolling",
            Self::Zoom => "the zoom",
            Self::Caret => "the caret",
            Self::Focus => "the focus",
        })
    }
}

impl Display for Stop {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NothingThere => "nothing is there",
            Self::NotShown => "not shown yet",
            Self::Gone => "gone",
            Self::Hidden => "hidden",
            Self::Disabled => "disabled",
            Self::Behind => "behind a dialog",
            Self::Stale => "asked of a control that has changed",
            Self::Unsupported => "no such action there",
            Self::BadValue => "no such value",
            Self::Declined => "declined",
            Self::LetGoElsewhere => "let go elsewhere",
        })
    }
}

impl Display for PartRef {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.role.unwrap_or("element"))?;
        self.key.as_ref().map_or(Ok(()), |key| write!(f, " #{key}"))
    }
}

impl Display for TargetRef {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.part)?;
        if let Some(Place { item, column }) = self.at {
            write!(f, " {item}")?;
            column.map_or(Ok(()), |column| write!(f, ":{column}"))?;
        }
        self.within
            .as_ref()
            .map_or(Ok(()), |within| write!(f, " of {within}"))
    }
}

/// The step, with its details if there are any.
pub(super) fn what(record: &InteractionRecord) -> String {
    let mut what = record.step.to_string();
    if let Some(Detail { at, letter }) = &record.detail {
        if let Some(letter) = letter {
            what += &format!(" ({letter})");
        }
        if let Some((x, y)) = at {
            what += &format!(" at {x:.0}, {y:.0}");
        }
    }
    what
}

/// One line without the frame, which isn't known when a trace is written.
impl Display for InteractionRecord {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.route, what(self))?;
        if let Some(target) = &self.target {
            write!(f, " on {target}")?;
        }
        write!(f, ", {}", self.outcome)
    }
}
