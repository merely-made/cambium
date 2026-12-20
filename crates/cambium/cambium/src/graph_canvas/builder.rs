use super::*;

impl<Id, Kind> GraphCanvasSwatch<Id, Kind> {
    pub fn new(leaf_key: u64, graph: GraphCanvasSubgraph<Id, Kind>) -> Self {
        Self {
            leaf_key,
            graph,
            relations: Vec::new(),
            relation_lines: Vec::new(),
            node_footprints: Vec::new(),
            node_attrs: Vec::new(),
            focus_request: None,
            visible_labels: Vec::new(),
            label_placements: Vec::new(),
            atlas: None,
            selected: None,
            focus: None,
            hovered: None,
            viewport: GraphViewport::default(),
            width: 260,
            height: 128,
            node_radius: 5.0,
            edge_width: 1.0,
            hit_size: 44.0,
            label: "Related graph".to_string(),
            show_expand: true,
            show_labels: false,
            cull_labels: true,
            defer_drag_rebuild: false,
        }
    }

    #[must_use]
    pub fn with_size(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    #[must_use]
    pub fn with_expand(mut self, on: bool) -> Self {
        self.show_expand = on;
        self
    }

    #[must_use]
    pub fn with_node_labels(mut self, on: bool) -> Self {
        self.show_labels = on;
        self
    }

    #[must_use]
    pub fn with_label_culling(mut self, on: bool) -> Self {
        self.cull_labels = on;
        self
    }

    #[must_use]
    pub fn with_deferred_drag_rebuild(mut self, on: bool) -> Self {
        self.defer_drag_rebuild = on;
        self
    }

    #[must_use]
    pub fn with_atlas(mut self, atlas: GraphCanvasAtlas<Id>) -> Self {
        self.atlas = Some(atlas);
        self
    }

    #[must_use]
    pub fn with_relations(mut self, relations: Vec<GraphCanvasRelation<Id>>) -> Self
    where
        Id: PartialEq,
    {
        self.relations.clear();
        for mut relation in relations {
            if let Some(key) = &relation.link_key {
                relation.id = key.stable_id();
                if relation.visible {
                    if let Some(peer) = self.relations.iter_mut().find(|peer| {
                        peer.visible
                            && peer.link_key.as_ref() == Some(key)
                            && ((peer.from == relation.from && peer.to == relation.to)
                                || (peer.from == relation.to && peer.to == relation.from))
                    }) {
                        let marks = if peer.from == relation.from {
                            relation.marks
                        } else {
                            relation.marks.reversed()
                        };
                        peer.marks.merge(marks);
                        peer.strength += relation.strength.max(0.0);
                        peer.emphasized |= relation.emphasized;
                        continue;
                    }
                }
            }
            self.relations.push(relation);
        }
        self
    }

    #[must_use]
    pub fn with_relation_lines(mut self, lines: Vec<(String, RelationLine)>) -> Self {
        self.relation_lines = lines;
        self
    }

    pub(super) fn relation_line(&self, kind: &str) -> RelationLine {
        self.relation_lines
            .iter()
            .find(|(named, _)| named == kind)
            .map_or(RelationLine::Solid, |(_, line)| *line)
    }
}
