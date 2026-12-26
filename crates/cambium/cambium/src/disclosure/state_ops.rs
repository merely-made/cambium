use super::*;

impl DisclosureState {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            expanded: false,
            disabled: false,
        }
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn toggle(&mut self) {
        if !self.disabled {
            self.expanded = !self.expanded;
        }
    }
}

impl AccordionConfig {
    pub fn with_heading_level(mut self, level: u8) -> Self {
        self.heading_level = level.clamp(1, 6);
        self
    }

    pub fn with_panel_regions(mut self, panel_regions: bool) -> Self {
        self.panel_regions = panel_regions;
        self
    }
}

impl<Id> AccordionState<Id> {
    pub fn new() -> Self {
        Self {
            id: "cambium-accordion".into(),
            label: "Sections".into(),
            expanded: Vec::new(),
            mode: AccordionMode::Multiple,
            collapsible: true,
        }
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn single(mut self, collapsible: bool) -> Self {
        self.mode = AccordionMode::Single;
        self.collapsible = collapsible;
        self.expanded.truncate(1);
        self
    }

    pub fn with_expanded(mut self, expanded: impl IntoIterator<Item = Id>) -> Self
    where
        Id: Eq,
    {
        self.expanded.clear();
        for id in expanded {
            if !self.expanded.contains(&id) {
                self.expanded.push(id);
            }
            if self.mode == AccordionMode::Single {
                break;
            }
        }
        self
    }
}

impl<Id> AccordionState<Id>
where
    Id: Clone + Eq,
{
    pub fn is_expanded(&self, id: &Id) -> bool {
        self.expanded.contains(id)
    }

    pub fn toggle(&mut self, id: Id) {
        if let Some(position) = self.expanded.iter().position(|open| open == &id) {
            if self.collapsible {
                self.expanded.remove(position);
            }
            return;
        }
        if self.mode == AccordionMode::Single {
            self.expanded.clear();
        }
        self.expanded.push(id);
    }
}

impl<Id> AccordionItem<Id> {
    pub fn new(id: Id, label: impl Into<String>, body: impl Into<String>) -> Self
    where
        Id: ToString,
    {
        let dom_id = id.to_string();
        Self {
            id,
            dom_id,
            label: label.into(),
            body: body.into(),
        }
    }

    pub fn with_dom_id(mut self, dom_id: impl Into<String>) -> Self {
        self.dom_id = dom_id.into();
        self
    }
}
