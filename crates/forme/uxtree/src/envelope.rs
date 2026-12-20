use accesskit::{NodeId, TreeId};

pub type TreeAddress = (TreeId, NodeId);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AddressSpace<I> {
    Producer(I),
    Grafted(TreeId),
}

pub type FederatedAddress<I> = Address<AddressSpace<I>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Address<I> {
    pub instance: I,
    pub local: NodeId,
}

impl<I> Address<I> {
    pub fn new(instance: I, local: NodeId) -> Self {
        Self { instance, local }
    }
}

impl<I> FederatedAddress<I> {
    pub fn producer(instance: I, local: NodeId) -> Self {
        Self::new(AddressSpace::Producer(instance), local)
    }

    pub fn grafted((tree, local): TreeAddress) -> Self {
        Self::new(AddressSpace::Grafted(tree), local)
    }

    pub fn tree_address(&self) -> Option<TreeAddress> {
        match &self.instance {
            AddressSpace::Producer(_) => None,
            AddressSpace::Grafted(tree) => Some((*tree, self.local)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stability {
    Life,
    Scoped { revision: u64 },
    Derived { generation: Option<u64> },
    Authored,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Envelope<I, P, D> {
    pub address: Address<I>,
    pub stability: Stability,
    pub provenance: P,
    pub action_ids: Vec<String>,
    pub domain_ref: Option<D>,
    pub authored_key: Option<String>,
}

impl<I, P, D> Envelope<I, P, D> {
    fn declared(address: Address<I>, stability: Stability, provenance: P) -> Self {
        Self {
            address,
            stability,
            provenance,
            action_ids: Vec::new(),
            domain_ref: None,
            authored_key: None,
        }
    }

    pub fn life(address: Address<I>, provenance: P) -> Self {
        Self::declared(address, Stability::Life, provenance)
    }

    pub fn scoped(address: Address<I>, revision: u64, provenance: P) -> Self {
        Self::declared(address, Stability::Scoped { revision }, provenance)
    }

    pub fn derived(address: Address<I>, generation: Option<u64>, provenance: P) -> Self {
        Self::declared(address, Stability::Derived { generation }, provenance)
    }

    pub fn authored(address: Address<I>, key: impl Into<String>, provenance: P) -> Self {
        let mut envelope = Self::declared(address, Stability::Authored, provenance);
        envelope.authored_key = Some(key.into());
        envelope
    }
}

#[cfg(test)]
mod tests;
