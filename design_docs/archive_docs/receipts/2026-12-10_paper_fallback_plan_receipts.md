# Paper fallback checks

## 2026-12-15

- Tabard: `cargo test -p tabard` passed including the 24 built-in combinations,
  authored/custom fallback, CSS resolution and DTCG export. Before implementation,
  light ActiveText (#ff0000) contrasted 3.644, 3.664, 3.668, 3.668, 3.671 and
  3.669 against default, light, dark, high_contrast, merely and graphshell_night
  respectively (D17). All ordinary and visited pairs passed.
- Workshop: `cargo check -p tabard-workshop` passed. The first full test run compared
  local accessibility bounds at (0,0) to painted bounds at (14,164). Applied the
  ancestor transforms per D71, retaining the exact comparison. The full
  `cargo test -p tabard-workshop` rerun passed, including all nine surface tests.
  Logs: Code/testing/cambium/paper-20261215/.
- Inker: the default `theme` filter ran zero tests. With `--features smolweb`
  four passed, including scroll, fold and focus after repaint. Logs:
  Code/testing/inker/paper-20261215/.
- Mere: `cargo test -p pandect -- application_settings_store` caught a change in the
  serialized bytes of existing files. After omitting the two defaults all eight passed.
  Logs: Code/testing/mere/paper-20261215/.
- Turnstone: the preflight on Genet adf5c3b2 lacked the new API. After resolving
  Genet 4bc64ceef33, Cambium ddd4e436, Mere 1e3b75c68 and Inker 4682279,
  `cargo check --lib --tests` passed, as did `cargo test --lib -- settings`
  (121). The first `cargo test --lib -- content_pool` assumed placement didn't draw.
  After checking the actual Pelt input path, asserted the first returned frame's generation
  and colour instead (F15). All 16 passed, including D17 at 24 theme/mode combinations.
- Headed Turnstone, isolated profiles under Code/testing/turnstone/paper-20261215/.
  The baseline on a .txt file returned success despite a failed spawn (F16).
  The original Gemini fixture closed TLS without close_notify; the local fixture copy
  sends a clean shutdown. The older Reader script's list-row target missed; selected
  Reader using Change viewer and its engine radio. Only the Workbench appearance was
  visible with Inspector open, so checked its role and viewport, not a hidden inset.
  The first Settings script scrolled past the controls; a generic toggle did not save
  the page choice. The physical switch and named Warm radio in ui3 saved false/warm.
- `verify.py` in that local directory checked 48 native captures: the first scenario
  capture after opening each surface, then the settled image, for six documents in
  four profiles (light1/netlight, dark1/netdark4, off1/netoff, warm1/netwarm).
  Merely HTML, literal text and Reader showed #faf5e7/#231f15 or #1c180e/#f3eee0.
  With page colours off, bare HTML and text were #ffffff/#000000 and a light/dark
  scheme list still selected #121212/#f5f5f5. Authored body #f4efe3/#153040 stayed
  fixed. Warm Reader used #16181c/#e6e3dc; Gemini retained its own light/dark pairs.
  These are application captures, not a recording of every display refresh.
- The page switch precedes Show shellbar. Updated two scenarios to focus the correct
  row by id, then step to its switch. `settings_reactive` passed and persisted the
  shellbar change. Additional multi-window checks are **unverified**: the draft
  checks passed through Float but the presentation watchdog stopped
  `settings_pane_move` at Tear out (including an isolated rerun). The unmodified
  `frame_lens_scroll` and a separate Overview tear-out without Settings or a
  document also hit the ten-second timeout. One extra cold run failed before
  main presentation. Logs/captures retained under the same local directory.
- Turnstone's first commit hook rejected a split Graphshell resolution (29 packages
  at dd9bfc05 and eight at c4ae3c1a). The intervening diff is three documentation
  files. Restored all 37 to dd9bfc05 and checked all 47 Genet packages at 4bc64ceef33.
  `house convergence`, `cargo check --lib --tests` and the combined
  `cargo test --lib -- content_pool settings` rerun passed (137 tests).
