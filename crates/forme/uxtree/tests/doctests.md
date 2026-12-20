```rust
use accesskit::NodeId;
use uxtree::envelope::{Address, Envelope, Stability};

let address = Address::new(7_u64, NodeId(12));
let envelope: Envelope<_, _, (u64, u64)> =
    Envelope::scoped(address, 3, ("document", "owner witness"));
assert_eq!(envelope.stability, Stability::Scoped { revision: 3 });
assert!(envelope.action_ids.is_empty());
```
