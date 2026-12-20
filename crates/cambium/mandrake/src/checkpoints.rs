use std::collections::BTreeMap;

use taproot::ProbeSnapshot;

pub type Checkpoint = BTreeMap<String, String>;

#[derive(Clone, Copy)]
pub struct Checkpoints<'a>(pub(crate) &'a BTreeMap<String, Checkpoint>);

impl<'a> Checkpoints<'a> {
    pub fn get(&self, name: &str) -> Option<&'a Checkpoint> {
        self.0.get(name)
    }

    pub fn field(&self, name: &str, field: &str) -> Option<&'a str> {
        self.0.get(name)?.get(field).map(String::as_str)
    }

    pub fn names(&self) -> impl Iterator<Item = &'a str> {
        self.0.keys().map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn compare(
        &self,
        verb: &str,
        name: &str,
        fields: &[&str],
        now: &ProbeSnapshot,
    ) -> Result<(), String> {
        let before = self
            .get(name)
            .ok_or_else(|| format!("unknown checkpoint {name}"))?;
        for field in fields {
            let first = before
                .get(*field)
                .ok_or_else(|| format!("checkpoint {name} has no {field}"))?;
            let current = now
                .field(field)
                .ok_or_else(|| format!("no snapshot field {field}"))?;
            let held = match verb {
                "same" => first == current,
                "differs" => first != current,
                "more" => {
                    let counter = |value: &str, tense: &str| {
                        value
                            .parse::<u64>()
                            .map_err(|_| format!("{field} {tense} a counter"))
                    };
                    counter(current, "is not")? > counter(first, "was not")?
                },
                "dropped" => {
                    let number = |value: &str, tense: &str| {
                        value
                            .parse::<f64>()
                            .map_err(|_| format!("{field} {tense} a number"))
                    };
                    number(current, "is not")? < number(first, "was not")?
                },
                _ => return Err(format!("unknown checkpoint verb {verb}")),
            };
            if !held {
                return Err(format!("{verb} {name} {field}: {first} -> {current}"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "checkpoints/tests.rs"]
mod tests;
