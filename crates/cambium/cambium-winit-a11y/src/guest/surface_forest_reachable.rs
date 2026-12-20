use super::*;

impl SurfaceForest {
    pub(super) fn same_attachment(&self, other: &Self) -> bool {
        self.root == other.root && self.lineages[&self.root] == other.lineages[&other.root]
    }

    pub(super) fn reachable(&self) -> Result<HashSet<TreeId>, String> {
        let mut found = HashSet::new();
        let mut pending = vec![self.root];
        while let Some(id) = pending.pop() {
            if id == TreeId::ROOT || !found.insert(id) {
                return Err(
                    "foreign tree graph has a root collision, cycle or multiple parents".into(),
                );
            }
            if let Some(tree) = self.trees.get(&id) {
                pending.extend(tree.children().into_iter().rev());
            }
        }
        Ok(found)
    }

    pub(super) fn ready(&self) -> bool {
        self.declared.iter().all(|id| self.trees.contains_key(id))
    }

    pub(super) fn reset_publication(&mut self) {
        for tree in self.trees.values_mut() {
            tree.publication = Grafts::new();
        }
    }

    pub(super) fn prepare(&mut self, id: TreeId) -> Result<Vec<TreeUpdate>, String> {
        let tree = self.trees.get(&id).ok_or("foreign forest is incomplete")?;
        let snapshot = tree.snapshot(id);
        let children = tree.children();
        let mut frames = HashMap::new();
        let mut guests = Vec::new();
        for child in children {
            let frame = self.prepare(child)?;
            guests.push((child, frame[0].clone()));
            frames.insert(child, frame);
        }
        let composition = Composition::new(snapshot, guests).map_err(|error| error.to_string())?;
        let updates = self
            .trees
            .get_mut(&id)
            .unwrap()
            .publication
            .frame(composition);
        Ok(expand(updates, &frames))
    }
}
