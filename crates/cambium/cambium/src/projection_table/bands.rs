use scenograph::table::CollapsedGroups;

use super::ProjectionTable;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Band {
    Row(u32),
    Heading(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableHeadingView {
    pub group: usize,
    pub key: String,
    pub level: usize,
    pub label: String,
    pub count: usize,
    pub collapsed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TableBandView {
    Row(usize),
    Heading(TableHeadingView),
}

impl ProjectionTable {
    pub(super) fn rebuild_bands(&mut self) {
        let mut bands = Vec::with_capacity(self.rows.len() + self.groups.len());
        let mut hidden_until = 0;
        let mut next_row = 0;
        let push_rows = |bands: &mut Vec<Band>, from: usize, to: usize, hidden: usize| {
            bands.extend((from.max(hidden)..to.max(hidden)).map(|rank| Band::Row(rank as u32)));
        };
        for (index, group) in self.groups.iter().enumerate() {
            push_rows(&mut bands, next_row, group.start, hidden_until);
            next_row = group.start;
            if group.start < hidden_until {
                continue;
            }
            bands.push(Band::Heading(index as u32));
            if self.collapsed.is_collapsed(&group.path) {
                hidden_until = group.start + group.count;
            }
        }
        push_rows(&mut bands, next_row, self.rows.len(), hidden_until);
        self.bands = bands;
        if self.focus.row.is_some_and(|row| row >= self.bands.len()) {
            self.focus.row = self.bands.len().checked_sub(1);
        }
        self.scroll_to(self.scroll);
    }

    pub fn band_count(&self) -> usize {
        self.bands.len()
    }

    pub fn band(&self, index: usize) -> Option<TableBandView> {
        Some(match *self.bands.get(index)? {
            Band::Row(rank) => TableBandView::Row(rank as usize),
            Band::Heading(group) => {
                let group = group as usize;
                let band = &self.groups[group];
                TableBandView::Heading(TableHeadingView {
                    group,
                    key: serde_json::to_string(&band.path).unwrap_or_default(),
                    level: band.level,
                    label: self.heading_label(group),
                    count: band.count,
                    collapsed: self.collapsed.is_collapsed(&band.path),
                })
            },
        })
    }

    pub fn band_row(&self, index: usize) -> Option<usize> {
        match self.bands.get(index)? {
            Band::Row(rank) => Some(*rank as usize),
            Band::Heading(_) => None,
        }
    }

    pub fn heading_label(&self, group: usize) -> String {
        let Some(band) = self.groups.get(group) else {
            return String::new();
        };
        let field = band.path.0.last().map_or("", |step| step.field.as_str());
        let name = self
            .columns
            .iter()
            .find(|column| column.field == field)
            .map_or(field, |column| column.name.as_str());
        band.label(name)
    }

    pub fn group_count(&self) -> usize {
        self.groups.len()
    }

    pub fn toggle_group(&mut self, group: usize) {
        if let Some(band) = self.groups.get(group) {
            let anchor = self.focus_anchor();
            self.collapsed.toggle(band.path.clone());
            self.rebuild_bands();
            self.restore_focus(anchor);
        }
    }

    pub fn toggle_band(&mut self, index: usize) -> bool {
        match self.bands.get(index) {
            Some(Band::Heading(group)) => {
                self.toggle_group(*group as usize);
                true
            },
            _ => false,
        }
    }

    pub fn collapsed(&self) -> &CollapsedGroups {
        &self.collapsed
    }

    pub fn set_collapsed(&mut self, collapsed: CollapsedGroups) {
        self.collapsed = collapsed;
        self.rebuild_bands();
    }
}
