use super::*;

impl A11yRequest {
    pub fn new(action: A11yAction, target: A11yTarget) -> Self {
        Self {
            action,
            target,
            provenance: None,
        }
    }

    pub fn bind_publication(
        mut self,
        owner: &A11yOwner,
        dom: &WindowDom<'_>,
        leaves: &LeafRegistry<u64>,
        producers: &ProducerRegistry,
    ) -> Self {
        if self.provenance.is_none() {
            self.provenance = Some(a11y_provenance::A11yProvenance::capture(
                owner,
                &self.target,
                dom,
                leaves,
                producers,
            ));
        }
        self
    }

    pub fn same_publication_target(&self, other: &Self) -> bool {
        self.target == other.target
            && self
                .provenance
                .as_ref()
                .zip(other.provenance.as_ref())
                .is_some_and(|(a, b)| a == b)
    }

    pub(crate) fn publication_is_current(
        &self,
        owner: &A11yOwner,
        dom: &WindowDom<'_>,
        leaves: &LeafRegistry<u64>,
        producers: &ProducerRegistry,
    ) -> bool {
        self.provenance
            .as_ref()
            .is_none_or(|binding| binding.is_current(owner, &self.target, dom, leaves, producers))
    }

    pub fn node(action: A11yAction, node: NodeId) -> Self {
        Self::new(action, A11yTarget::Node(node))
    }

    pub fn produced(action: A11yAction, produced: ProducedAction) -> Self {
        Self::new(action, A11yTarget::Produced(produced))
    }
}
