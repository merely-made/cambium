use crate::{TabStack, TileId, TilePath};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawerGeometry {
    pub trigger: (f32, f32, f32, f32),
    pub panel_size: (f32, f32),
    pub bounds: (f32, f32, f32, f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CollapsedStack {
    pub label: String,
    pub rail_width: f32,
    pub open: bool,
    pub drawer: Option<DrawerGeometry>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StackPresentation {
    pub anchor: TileId,
    pub min_width: f32,
    pub collapsed: Option<CollapsedStack>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SplitPresentation {
    pub path: TilePath,
    pub fractions: Vec<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentationEvent {
    Opened(TileId),
    Closed(TileId),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorkbenchPresentation {
    pub stacks: Vec<StackPresentation>,
    pub splits: Vec<SplitPresentation>,
    pub return_focus: Option<TileId>,
    pub focus_return_requested: bool,
}

impl WorkbenchPresentation {
    pub fn stack(&self, stack: &TabStack) -> Option<&StackPresentation> {
        self.stacks
            .iter()
            .find(|entry| stack.tabs.iter().any(|tile| tile.id == entry.anchor))
    }

    pub fn fractions(&self, path: &[usize], count: usize) -> Option<&[f32]> {
        self.splits
            .iter()
            .find(|entry| {
                entry.path.0 == path
                    && entry.fractions.len() == count
                    && entry
                        .fractions
                        .iter()
                        .all(|value| value.is_finite() && *value >= 0.0)
                    && entry.fractions.iter().any(|value| *value > 0.0)
            })
            .map(|entry| entry.fractions.as_slice())
    }

    pub fn apply(&mut self, event: PresentationEvent) -> bool {
        let (anchor, open) = match event {
            PresentationEvent::Opened(anchor) => (anchor, true),
            PresentationEvent::Closed(anchor) => (anchor, false),
        };
        let Some(collapsed) = self
            .stacks
            .iter_mut()
            .find(|entry| entry.anchor == anchor)
            .and_then(|entry| entry.collapsed.as_mut())
        else {
            return false;
        };
        if collapsed.open == open {
            return false;
        }
        collapsed.open = open;
        self.focus_return_requested = !open;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ContentSource, Tile, TileTree};

    #[test]
    fn folding_and_opening_preserve_the_entire_canonical_tree() {
        let tree = TileTree::Stack(TabStack {
            tabs: vec![Tile {
                id: TileId(7),
                title: "Reading".into(),
                content: ContentSource::Open {
                    kind: "test".into(),
                    id: "7".into(),
                },
                accent: None,
            }],
            active: 0,
        });
        let snapshot = tree.clone();
        let mut presentation = WorkbenchPresentation {
            stacks: vec![StackPresentation {
                anchor: TileId(7),
                min_width: 280.0,
                collapsed: Some(CollapsedStack {
                    label: "Reading".into(),
                    rail_width: 28.0,
                    open: false,
                    drawer: None,
                }),
            }],
            ..Default::default()
        };
        assert!(presentation.apply(PresentationEvent::Opened(TileId(7))));
        assert!(!presentation.focus_return_requested);
        assert!(presentation.apply(PresentationEvent::Closed(TileId(7))));
        assert!(presentation.focus_return_requested);
        assert!(!presentation.apply(PresentationEvent::Opened(TileId(9))));
        assert_eq!(tree, snapshot);
        assert_eq!(
            presentation
                .stack(match &tree {
                    TileTree::Stack(s) => s,
                    _ => unreachable!(),
                })
                .unwrap()
                .min_width,
            280.0
        );
    }

    #[test]
    fn transient_fractions_validate_and_leave_canonical_shares_to_the_host() {
        let mut presentation = WorkbenchPresentation::default();
        presentation.splits.push(SplitPresentation {
            path: TilePath(vec![]),
            fractions: vec![0.2, 0.8],
        });
        assert_eq!(presentation.fractions(&[], 2), Some(&[0.2, 0.8][..]));
        assert_eq!(presentation.fractions(&[0], 2), None);
        assert_eq!(presentation.fractions(&[], 3), None);
        presentation.splits[0].fractions[0] = f32::NAN;
        assert_eq!(presentation.fractions(&[], 2), None);
    }
}
