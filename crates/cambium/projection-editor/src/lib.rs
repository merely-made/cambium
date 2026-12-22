use std::mem::{Discriminant, discriminant};

use backstep::History;
use scenograph::{ProjectionDefinition, ProjectionDraft, ValidationIssue};
pub use scenomise::draft_edit::DraftEdit;
use scenomise::registry::SolverRegistry;
use serde::{Deserialize, Serialize};
use workbench::{ContentSource, Tile, TileEvent, TileId, TileTree, Workbench, WorkbenchOutcome};

pub mod rules;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionPanel {
    #[default]
    Source,
    Reading,
    Encoding,
    Arrangement,
    Interaction,
    Preview,
    Provenance,
}

impl ProjectionPanel {
    pub const ALL: [Self; 7] = [
        Self::Source,
        Self::Reading,
        Self::Encoding,
        Self::Arrangement,
        Self::Interaction,
        Self::Preview,
        Self::Provenance,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Source => "Source",
            Self::Reading => "Reading",
            Self::Encoding => "Encoding",
            Self::Arrangement => "Arrangement",
            Self::Interaction => "Interaction",
            Self::Preview => "Preview",
            Self::Provenance => "Provenance",
        }
    }

    pub const fn tile_id(self) -> TileId {
        TileId(match self {
            Self::Source => 1,
            Self::Reading => 2,
            Self::Encoding => 3,
            Self::Arrangement => 4,
            Self::Interaction => 5,
            Self::Preview => 6,
            Self::Provenance => 7,
        })
    }

    pub const fn content_id(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Reading => "reading",
            Self::Encoding => "encoding",
            Self::Arrangement => "arrangement",
            Self::Interaction => "interaction",
            Self::Preview => "preview",
            Self::Provenance => "provenance",
        }
    }

    pub const fn from_tile_id(id: TileId) -> Option<Self> {
        match id.0 {
            1 => Some(Self::Source),
            2 => Some(Self::Reading),
            3 => Some(Self::Encoding),
            4 => Some(Self::Arrangement),
            5 => Some(Self::Interaction),
            6 => Some(Self::Preview),
            7 => Some(Self::Provenance),
            _ => None,
        }
    }
}

pub const PROJECTION_EDITOR_PANEL_KIND: &str = "scenomise.projection-editor.panel";

fn projection_editor_workbench() -> Workbench {
    let tabs = ProjectionPanel::ALL
        .into_iter()
        .map(|panel| Tile {
            id: panel.tile_id(),
            title: panel.label().to_owned(),
            content: ContentSource::Open {
                kind: PROJECTION_EDITOR_PANEL_KIND.to_owned(),
                id: panel.content_id().to_owned(),
            },
            accent: None,
        })
        .collect();
    Workbench::new(TileTree::stack(tabs, 0))
}

pub const COALESCE_WINDOW_MS: u64 = 400;

type EditorStep = (ProjectionDraft, ProjectionPanel);

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectionEditor {
    draft: ProjectionDraft,
    panel: ProjectionPanel,
    workspace: Workbench,
    history: History<EditorStep, Discriminant<DraftEdit>>,
}

impl ProjectionEditor {
    pub fn new(draft: ProjectionDraft) -> Self {
        Self {
            draft,
            panel: ProjectionPanel::default(),
            workspace: projection_editor_workbench(),
            history: History::new().with_window(COALESCE_WINDOW_MS),
        }
    }

    pub fn draft(&self) -> &ProjectionDraft {
        &self.draft
    }

    pub fn panel(&self) -> ProjectionPanel {
        self.panel
    }

    pub fn workspace(&self) -> &Workbench {
        &self.workspace
    }

    pub fn apply_workspace(&mut self, event: &TileEvent) -> WorkbenchOutcome {
        let outcome = self.workspace.apply(event);
        if outcome.changed() {
            if let TileEvent::Activated(id) = event
                && let Some(panel) = ProjectionPanel::from_tile_id(*id)
            {
                self.panel = panel;
            }
            if self.workspace.tree().find(self.panel.tile_id()).is_none()
                && let Some(panel) = first_active_panel(self.workspace.tree())
            {
                self.panel = panel;
            }
        }
        outcome
    }

    pub fn select_panel(&mut self, panel: ProjectionPanel) {
        let _ = self.workspace.apply(&TileEvent::Activated(panel.tile_id()));
        self.panel = panel;
    }

    pub fn reduce(&mut self, edit: DraftEdit, now_ms: u64) {
        let before = (self.draft.clone(), self.panel);
        let single = matches!(
            edit,
            DraftEdit::SetSort(_) | DraftEdit::SetFilter(_) | DraftEdit::SetGroup(_)
        );
        let key = (!single).then(|| discriminant(&edit));
        edit.apply(&mut self.draft);
        if self.draft != before.0 {
            self.history.record(before, key, now_ms);
        }
    }

    pub fn edit_field(
        &mut self,
        field: &str,
        value: &str,
        now_ms: u64,
        registry: &SolverRegistry,
    ) -> Result<(), String> {
        let edit = DraftEdit::for_field(&self.draft, field, value, registry)?;
        self.reduce(edit, now_ms);
        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        let current = (self.draft.clone(), self.panel);
        self.history
            .undo(current)
            .map(|step| self.restore(step))
            .is_some()
    }

    pub fn redo(&mut self) -> bool {
        let current = (self.draft.clone(), self.panel);
        self.history
            .redo(current)
            .map(|step| self.restore(step))
            .is_some()
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn is_dirty(&self) -> bool {
        self.history.is_dirty()
    }

    pub fn break_run(&mut self) {
        self.history.break_run();
    }

    fn restore(&mut self, (draft, panel): EditorStep) {
        self.draft = draft;
        self.select_panel(panel);
    }

    pub fn validate(&self) -> Result<(), Vec<ValidationIssue>> {
        self.draft.validate()
    }

    pub fn save<S: ProjectionDefinitionSink>(
        &mut self,
        sink: &mut S,
    ) -> Result<(), SaveError<S::Error>> {
        let definition = self.draft.to_definition().map_err(SaveError::Invalid)?;
        sink.save(&definition).map_err(SaveError::Sink)?;
        self.history.mark_saved();
        Ok(())
    }

    pub fn load_stored(&mut self, draft: ProjectionDraft) {
        if draft != self.draft {
            self.history
                .record((self.draft.clone(), self.panel), None, 0);
            self.draft = draft;
        }
        self.history.mark_saved();
    }

    pub fn forget_saved(&mut self) {
        self.history.forget_saved();
    }

    pub fn mark_saved(&mut self) {
        self.history.mark_saved();
    }
}

fn first_active_panel(tree: &TileTree) -> Option<ProjectionPanel> {
    match tree {
        TileTree::Stack(stack) => stack
            .tabs
            .get(stack.active)
            .and_then(|tile| ProjectionPanel::from_tile_id(tile.id)),
        TileTree::Split { children, .. } => children
            .iter()
            .find_map(|branch| first_active_panel(&branch.tree)),
    }
}

pub trait ProjectionDefinitionSink {
    type Error;

    fn save(&mut self, definition: &ProjectionDefinition) -> Result<(), Self::Error>;
}

#[derive(Debug, Eq, PartialEq)]
pub enum SaveError<E> {
    Invalid(Vec<ValidationIssue>),
    Sink(E),
}

#[cfg(test)]
mod tests;
