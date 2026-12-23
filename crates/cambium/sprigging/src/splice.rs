use std::fmt;

use paint_list_api::{ClipKind, ClipSpec, LayoutPoint, LayoutRect, PaintCmd};

use crate::Size;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Nesting {
    Clip,
    Transform,
    Layer,
    Shadow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpliceFault {
    ClosesNothing {
        at: usize,
        kind: Nesting,
    },
    ClosesAnother {
        at: usize,
        kind: Nesting,
        open: Nesting,
    },
    LeftOpen {
        kind: Nesting,
        count: usize,
    },
}

impl fmt::Display for SpliceFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ClosesNothing { at, kind } => {
                write!(f, "command {at} closes a {kind:?} that is not open")
            },
            Self::ClosesAnother { at, kind, open } => {
                write!(f, "command {at} closes a {kind:?} inside an open {open:?}")
            },
            Self::LeftOpen { kind, count } => {
                write!(f, "{count} left open, the last a {kind:?}")
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LeafRefusal {
    pub key: u64,
    pub leaf: &'static str,
    pub fault: SpliceFault,
}

pub fn check_splice(cmds: &[PaintCmd]) -> Result<(), SpliceFault> {
    let mut open = Vec::new();
    for (at, cmd) in cmds.iter().enumerate() {
        let kind = match cmd {
            PaintCmd::PushClip(_) => {
                open.push(Nesting::Clip);
                continue;
            },
            PaintCmd::PushTransform(_) => {
                open.push(Nesting::Transform);
                continue;
            },
            PaintCmd::PushLayer(_) => {
                open.push(Nesting::Layer);
                continue;
            },
            PaintCmd::PushShadow(_) => {
                open.push(Nesting::Shadow);
                continue;
            },
            PaintCmd::PopAllShadows => {
                while open.last() == Some(&Nesting::Shadow) {
                    open.pop();
                }
                continue;
            },
            PaintCmd::PopClip => Nesting::Clip,
            PaintCmd::PopTransform => Nesting::Transform,
            PaintCmd::PopLayer => Nesting::Layer,
            _ => continue,
        };
        match open.pop() {
            Some(top) if top == kind => {},
            Some(open) => return Err(SpliceFault::ClosesAnother { at, kind, open }),
            None => return Err(SpliceFault::ClosesNothing { at, kind }),
        }
    }
    match open.last() {
        Some(kind) => Err(SpliceFault::LeftOpen {
            kind: *kind,
            count: open.len(),
        }),
        None => Ok(()),
    }
}

pub(crate) fn contained(cmds: Vec<PaintCmd>, size: Size) -> Vec<PaintCmd> {
    if cmds.is_empty() {
        return cmds;
    }
    let mut out = Vec::with_capacity(cmds.len() + 2);
    out.push(PaintCmd::PushClip(ClipSpec {
        kind: ClipKind::Rect(LayoutRect::new(
            LayoutPoint::new(0.0, 0.0),
            LayoutPoint::new(size.width, size.height),
        )),
    }));
    out.extend(cmds);
    out.push(PaintCmd::PopClip);
    out
}
