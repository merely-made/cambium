# Conformance plan checks

## 2026-12-22

Baseline on 94d3bcb6, Windows, debug build.

- `cargo clippy --workspace --all-targets`: no errors, existing warnings.
- 1,287 tests passed, none failed: `cambium` 505 and 2 for the catalog, `cambium-a11y` 66,
  `cambium-winit` 5, `cambium-desktop` 205, `cambium-rootstock` 303, `mandrake` 55,
  `meristem` 53, `sprigging` 30, `uxtree` 41, `workbench` 22. 26 ignored tests (other
  windows, graphics) were not run.

## 2026-12-23

Before CF2, on ea026ad3, debug build:

- The native mapping passed Click, Focus and a numeric SetValue and dropped the other ten
  actions. A click that nothing handled was reported as dispatched. Tab and assistive clicks
  reached controls behind a modal dialog, and the dialog did not publish that it is modal.
  `select` committed on each arrow and Escape kept the change.
- A window of 500 buttons: one projection 37.3 ms, ten focus requests 401.6 ms. 5,000
  buttons: 442.6 ms and 4.26 s.

After CF2 and CF12, 5,000 buttons, same machine and build
(`cargo test -p cambium-rootstock --lib timings_with_five_thousand_buttons -- --ignored --nocapture`):

| Step | Time |
| --- | --- |
| Publish the window | 370.77 ms |
| Sync, nothing changed | 48.20 µs |
| Sync, nothing changed, with a leaf | 70.90 µs |
| Ten requests that move focus | 614.66 ms |
| A hundred requests that change nothing | 805.60 µs |
| Ten steps of Tab, each rebuilding the app's view | 1.32 s |

Before, a window with a leaf composed its whole tree on every sync.

- Chromium 151 headless with WebGPU, `examples/actions_page` through `run.mjs`: 21 of 21
  checks. The screenshot shows the page as drawn.
- Windows UI Automation from a separate process, `scripts/windows-actions-receipt.ps1`
  against `examples/actions.rs`: the first run passed 16 of 17. The failing check asked for
  an offscreen property that AccessKit's Windows adapter does not provide, which also let the
  next check pass without testing anything. Both now compare the row's rectangle with the
  list's: 17 of 17.
- JSON and the screenshot are in `Code/testing/cambium/2026-12-23-actions/`.
- One run of the `cambium-rootstock` tests hung for nine minutes. Sampling the stuck thread
  put it inside `nvoglv64.dll`, NVIDIA's driver, under the Vulkan validation layer. The rerun
  passed with the 22 graphics tests on their own.

On cb777d1e (Genet a50379d, Netrender 65c0278) with CF2 and CF12, debug build:

- `cargo test --workspace`: 1,846 passed, 3 failed, 31 ignored, in 111 programs. The three also
  fail on cb777d1e without these changes: `pelt-core`
  `review_workspace_retirement_failed_host_install_preserves_capture` and
  `review_workspace_retirement_pending_then_first_prefix_only` (`workspace_retirement.rs:405`
  and `:362`), and `tabard-workshop`
  `release_production_preview_semantics_follow_native_bindings_and_geometry`, which compares
  bounds that are now relative to the parent with window coordinates.
- `cargo clippy --workspace --all-targets`: no errors, one warning on a line these changes add.
- The browser page again: 21 of 21. Windows UI Automation again: 17 of 17.
- After the lint fixes: `cambium --all-features --lib` 538 passed, the component catalog 2,
  `cambium-a11y` 60, and the 99 leaf, accessibility and semantics tests of `cambium-rootstock`.

With no tree composed until something asks, same base:

- The accessibility and semantics tests of `cambium-rootstock` 87 passed, `cambium-a11y` 60.
- Windows UI Automation: 17 of 17.

Both commits, before the push:

- `cargo test --workspace`: 1,849 passed, 3 failed, 31 ignored, in 132 programs. The three are
  the ones named above.
- `cargo check --all-targets` of the repositories that use Cambium, with this branch in place of
  theirs and Genet and Netrender moved to the revisions Cambium's main resolves:
  - Compile: Knot c939c87; Turnstone a67c9903; Woodshed f2787ea0 with Hocket, Redshank and
    Ringdown; Graphshell d1bb9571; Cleromancy 3c0f939; Isocosm e7a87902 with `cosmograph-host`,
    `eponym`, `mesocosm` and `shared/isomere`.
  - Turnstone's web port compiles for `wasm32-unknown-unknown` once its lock takes Graphshell,
    Distillery and Murm from Turnstone's main workspace. On Windows itself `mere-ipfs-reader`
    from Graphshell stops on two versions of `libp2p-identity`.
  - Isocosm's `shared/isometer` stops in `cubecl-core` 0.12.0-pre.3, whose macros its lock takes
    from 0.12.0-pre.4. `isometer`, `isometer-tactile`, `isometer-lens` and `isometer-render`
    were checked before that.
