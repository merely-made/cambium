use std::{collections::HashMap, hash::Hash};

#[derive(Clone, Debug, PartialEq)]
pub struct Published<A> {
    pub generation: u64,
    pub admission: A,
}

pub struct GenerationMap<K, A> {
    current: HashMap<K, Published<A>>,
    next_generation: u64,
}

impl<K, A> Default for GenerationMap<K, A> {
    fn default() -> Self {
        Self {
            current: HashMap::new(),
            next_generation: 0,
        }
    }
}

impl<K: Eq + Hash, A> GenerationMap<K, A> {
    pub fn publish(&mut self, admissions: HashMap<K, A>, mut same: impl FnMut(&A, &A) -> bool) {
        self.publish_by_key(admissions, |_, old, next| same(old, next));
    }

    pub fn publish_by_key(
        &mut self,
        admissions: HashMap<K, A>,
        mut same: impl FnMut(&K, &A, &A) -> bool,
    ) {
        self.current = admissions
            .into_iter()
            .map(|(key, admission)| {
                let generation = self
                    .current
                    .get(&key)
                    .filter(|old| same(&key, &old.admission, &admission))
                    .map_or_else(
                        || {
                            self.next_generation = self
                                .next_generation
                                .checked_add(1)
                                .expect("accessibility admission generations exhausted");
                            self.next_generation
                        },
                        |old| old.generation,
                    );
                (
                    key,
                    Published {
                        generation,
                        admission,
                    },
                )
            })
            .collect();
    }

    pub fn get(&self, key: &K) -> Option<&Published<A>> {
        self.current.get(key)
    }

    pub fn is_current(&self, key: &K, captured: &Published<A>) -> bool {
        self.get(key)
            .is_some_and(|current| current.generation == captured.generation)
    }

    pub fn entries(&self) -> &HashMap<K, Published<A>> {
        &self.current
    }
}

#[cfg(test)]
mod tests;
