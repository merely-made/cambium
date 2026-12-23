use sprigging::{LeafDescription, LeafRegistry};

use crate::{ProducerChildToken, ProducerRegistry, ProducerSemanticGeometry, ProducerSemantics};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Contributed {
    leaves: Vec<LeafDescription<u64>>,
    producers: Vec<SemanticInput>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SemanticInput {
    pub(crate) key: u64,
    pub(crate) registration: u64,
    pub(crate) said: Said,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Said {
    Revision(u64, Option<ProducerSemanticGeometry>),
    Semantics(Option<ProducerSemantics>, Vec<Option<ProducerChildToken>>),
}

impl Contributed {
    pub(crate) fn read(leaves: &LeafRegistry<u64>, producers: &ProducerRegistry) -> Self {
        Self {
            leaves: leaves.descriptions(),
            producers: producers.semantic_inputs(),
        }
    }

    pub(crate) fn composed(&mut self, leaves: &LeafRegistry<u64>) {
        self.leaves = leaves.descriptions();
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.leaves.is_empty() && self.producers.is_empty()
    }
}
