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
