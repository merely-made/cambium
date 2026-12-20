```compile_fail
use cambium::{on_click, text, PointerClick};
let _ = on_click::<_, (), (), (), _>(text("hi"), |_: &mut (), _: PointerClick| {});
```
