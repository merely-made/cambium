```compile_fail
use scenograph::{RuntimeSourceBinding, SourceBinding};

let runtime = RuntimeSourceBinding::new(SourceBinding::default(), ());
serde_json::to_vec(&runtime).unwrap();
```
