use std::panic::{AssertUnwindSafe, catch_unwind};

use super::{ContainedSession, RetainedSurfaceSession};

pub const STALE_SEARCH: &str = "The results changed. Search again.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceSearch {
    pub revision: String,
    pub label: String,
    pub prompt: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceSearchQuery {
    pub revision: String,
    pub text: String,
    pub limit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceSearchRow {
    pub id: String,
    pub title: String,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceSearchRows {
    pub revision: String,
    pub rows: Vec<SurfaceSearchRow>,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceSearchActivation {
    pub revision: String,
    pub id: String,
}

impl SurfaceSearch {
    pub fn admit(&self, query: &SurfaceSearchQuery) -> Result<(), String> {
        if query.revision != self.revision {
            return Err(STALE_SEARCH.into());
        }
        Ok(())
    }
}

impl SurfaceSearchRows {
    pub fn admit(&self, activation: &SurfaceSearchActivation) -> Result<&SurfaceSearchRow, String> {
        if activation.revision != self.revision {
            return Err(STALE_SEARCH.into());
        }
        self.rows
            .iter()
            .find(|row| row.id == activation.id)
            .ok_or_else(|| "That result is no longer offered.".into())
    }
}

impl<S: RetainedSurfaceSession> ContainedSession<S> {
    pub(super) fn search_contained(
        &mut self,
        query: SurfaceSearchQuery,
    ) -> Result<SurfaceSearchRows, String> {
        if self.failed() {
            return Err("The surface is unavailable.".into());
        }
        match catch_unwind(AssertUnwindSafe(|| self.session.search(query))) {
            Ok(result) => result,
            Err(payload) => {
                self.record("search", payload);
                Err("The surface is unavailable.".into())
            },
        }
    }

    pub(super) fn activate_search_row_contained(
        &mut self,
        activation: SurfaceSearchActivation,
    ) -> Result<(), String> {
        if self.failed() {
            return Err("The surface is unavailable.".into());
        }
        match catch_unwind(AssertUnwindSafe(|| self.session.activate_search_row(activation))) {
            Ok(result) => result,
            Err(payload) => {
                self.record("activate_search_row", payload);
                Err("The surface is unavailable.".into())
            },
        }
    }
}

#[cfg(test)]
mod tests;
