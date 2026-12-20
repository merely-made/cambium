use super::*;

impl<K> Default for ForeignA11y<K> {
    fn default() -> Self {
        Self {
            surfaces: HashMap::new(),
            owners: GraftTable::new(TreeId::ROOT),
            publication: Grafts::new(),
            mounted: HashSet::new(),
            dirty: false,
            published: HashMap::new(),
            published_forest: Vec::new(),
        }
    }
}
