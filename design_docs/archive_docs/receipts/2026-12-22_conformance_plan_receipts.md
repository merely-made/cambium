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

CF3's reading part and CF11, on fe4e7934 with Genet 7940d7f, Windows, debug build:

- `cargo test --workspace`: 1,909 passed, 3 failed, 32 ignored, in 132 programs. The three are
  the ones named above.
- `cargo clippy --workspace --all-targets`: no errors. One warning is on a line these changes
  add, in a test that asks for a range running backwards on purpose.
- Chromium 151 headless, `examples/actions_page` through `run.mjs`: 25 of 25 checks.
- Windows UI Automation from a separate process, `scripts/windows-actions-receipt.ps1`: 32 of 32.
  The new ones read a field whole, by letter, by word and by painted line, with an accent and a
  joined emoji kept together, letter boxes side by side and Hebrew running left; select from
  outside; scroll to the first and the last line; and find a read-only field kept and a password
  stated and unreadable.
- `uxtree`: 33 passed. The pinned ids were computed separately in Python, which also gives the
  published FNV-1a vectors.

Text runs in one field, `cambium-a11y` release build
(`timings_with_long_text -- --ignored --nocapture`), the best of six runs while the processor ran
at 40 % of its nominal speed. Each cell is layout and publication in ms. Every step took one round
and changed at most 54 nodes.

| Lines (bytes) | Open | Caret one letter on | Type a letter | Caret to the middle | Type there |
| --- | --- | --- | --- | --- | --- |
| 10 (189) | 25.3 | 0.03 + 0.12 | 1.36 + 0.36 | | |
| 100 (1,989) | 19.1 | 0.10 + 0.20 | 5.4 + 0.71 | 0.24 + 1.6 | 5.2 + 1.1 |
| 1,000 (20,889) | 95.9 | 0.63 + 1.1 | 42 + 4.0 | 2.2 + 7.6 | 44 + 7.8 |
| 5,000 (108,889) | 446 | 3.1 + 5.7 | 243 + 24 | 12 + 41 | 236 + 41 |
| 10,000 (218,889) | 873 | 6.7 + 12.5 | 465 + 50 | 25 + 83 | 479 + 91 |

Genet 7940d7f, which CF3 needs:

- `genet-livery`, `genet-render` and `genet-parley` on 44ae1711 with the change: 1,196 passed, none
  failed, 6 ignored. `genet-documents`, `genet-presenter`, `genet-scripted`, `taproot` and
  `genet-wpt` on 143dd3f0 with it: 375 passed, 4 failed, 33 ignored. The four are timeouts of the
  script worker in `genet-scripted` and also fail on 143dd3f0 alone.
- Laying out one typed letter with the change and on 44ae1711, twelve alternating rounds, release
  build, best (median) in ms: 100 lines 2.66 (3.30) and 2.14 (3.24), 1,000 lines 21.67 (27.91) and
  21.72 (28.31), 10,000 lines 231 (304) and 252 (297).

The repositories that use Cambium against 66caf5f0, `cargo check --all-targets` with Genet 7940d7f:

- Compile: Knot 90f64cb2 with `knot-document`; Woodshed 45f9bb8c with Hocket and Ringdown;
  Isocosm's `eponym`, `mesocosm`, `shared/isomere` and `shared/isometer` at ed8f29dc.
- Turnstone 39211565 stops on roster fields that Graphshell 95032779 had removed. Its own main has
  followed since.
- Redshank, Graphshell, Cleromancy, Isocosm itself and its `cosmograph-host` never compiled: each
  gave up after 15 minutes of waiting for cargo's lock. The pass below has them.

The rest of CF3, and shadows as shapes, on 6d537d4d with Genet a24a99b, Windows, debug build:

- `cargo test --workspace`: 1,964 passed, 3 failed, 32 ignored, in 113 programs. The three are the
  ones named above. One of the 1,964 failed in the full run, where its own markup lacked a space,
  and passed once that was corrected; one was written after the full run and passed alone.
- The component catalog, `--example component_catalog --all-features`: 2 passed, with the committed
  pages unchanged.
- Doc tests: 2 passed. `cargo clippy --workspace --all-targets`: no errors, and three warnings on
  lines these changes add, each for a call into Windows marked `unsafe`.
- Chromium 151 headless, `examples/actions_page` through `run.mjs`: 61 of 61 checks with WebGPU,
  with the portable renderer and with WebGL2. Without the shapes for shadows the same page passes
  51 with the portable renderer and fails the first one that looks at it: it never draws, and the
  console names the refused shadow.
- Windows UI Automation from a separate process: 32 of 32.
- Windows' own clipboard, `cambium-desktop` `tests/system_clipboard.rs`: text goes from a field to
  the clipboard and from there into another. It runs in the logon session's second window station,
  and `GetClipboardSequenceNumber` of the person at the machine read 611 before and after.
- Shadows as shapes against an exact Gaussian, each pixel of 40 shadows: at most 0.063 of the
  shadow's opacity off, and 0.111 at fully round ends with a wide blur.
- `cargo check --all-targets` of `cambium`, `cambium-rootstock`, `mandrake`, `cambium-a11y` and
  `cambium-desktop` from Windows for `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`: no
  errors. A stand-in answered for the C compiler, so types were checked and nothing was linked.
- The repositories that use Cambium, each at its main of the day with `cargo check --all-targets`:
  Turnstone 52631abe with its web workspace for wasm32; Graphshell 8f7a29c2; Knot 574f5183 with
  `knot-document`; Woodshed 739f880b with Hocket, Redshank and Ringdown; Cleromancy 026ce650;
  Isocosm 3b86a21e with `cosmograph-host`, `eponym`, `mesocosm`, `shared/isomere` and
  `shared/isometer`. All 16 compile. Each kept the lockfile recorded for its commit, with Genet and
  Netrender moved to the revisions Cambium was tested with.
- Not run: an input method in a window, which takes a person typing; the web fields on a phone.

2eab57ce, the rest of CF3 merged with ab902773, 7e1e7f67 and ef962e15:

- `cargo test --workspace` on Windows: 1,974 passed, 3 failed, 32 ignored. One run of
  Rootstock's tests ended in NVIDIA's driver (`nvoglv64.dll`), one was stopped after 280 s, and
  the third passed.
- The same on Linux (Fedora 45, x86_64, without a display): 1,972 passed, 3 failed, 32 ignored,
  in 134 programs. The three are the ones that fail on Windows.
- Not run again after the merge: the apps, Chromium and Windows UI Automation.

CF4 on 2eab57ce with Genet a24a99b, Windows, debug build:

- `cargo test --workspace`: 2,025 passed, 3 failed, 32 ignored, in 113 programs. The three are the
  ones named above. One of the 2,025 failed in the full run through a mistake in the test, and
  passed once that was corrected.
- That test is the one for resting the pointer on a hint. With `pointer-events: none` back on the
  hint it fails.
- The component catalog, `--example component_catalog --all-features`: 2 passed. Its pages are
  written again, one line in each.
- Chromium 151 headless, `examples/actions_page` through `run.mjs`: 99 of 99 checks with WebGPU,
  with the portable renderer and with WebGL2. On WebGL2 one check first read the page later than
  a hint stays. It now goes by the page's own clock.
- Windows UI Automation from a separate process: 32 of 32.
- `cargo check --all-targets` of `cambium`, `cambium-rootstock`, `mandrake`, `cambium-a11y` and
  `cambium-desktop` from Windows for `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`: no
  errors, with the stand-in for the C compiler.
- The repositories that use Cambium, each at its main of the day with `cargo check --all-targets`:
  Turnstone 9c3d559c with its web workspace; Knot bb11690f with `knot-document`; Woodshed c5b302ce
  with Hocket, Redshank and Ringdown; Cleromancy 0c577dbc; Graphshell 141080ad; Isocosm 3b86a21e
  with `cosmograph-host`, `eponym`, `mesocosm`, `shared/isomere` and `shared/isometer`. All 16
  compile but for Turnstone's own unit tests, which read `PackRow::paused` and so need a newer
  Graphshell than the one its lockfile records. Turnstone has one line of its own for
  `IdlePolicy::WakeAfter`.
- Turnstone's web workspace compiles once its Dramatis, Eidetic, Graphshell and Mere are the ones
  that Turnstone itself records, with the `rust-ipns` patch Turnstone has too. As recorded it
  stops in `command_packs` and `mere-ipfs-reader`, neither of which is Cambium's.
- Not run: a dialog or a hint with a screen reader, which takes a person; touch.

## 2026-12-24

6bd44d7c, which is CF4, on Linux (Fedora 45, x86_64, without a display):

- `cargo test --workspace`: 2,023 passed, 3 failed, 32 ignored, in 134 programs. The three are the
  ones that fail on Windows.

The first part of CF5 on 62510b17 with Genet 3cfa357 and Netrender b3f5f96, Windows, debug build:

- The test programs of `cargo test --workspace`, one after another: 2,093 passed, 3 failed, 32
  ignored, in 115 programs. The three are the ones named above. Rootstock's tests that draw ran one
  at a time, since several at once have hung in NVIDIA's driver.
- The same on e4e5fbb7, four commits later: 2,094 passed, the same 3 failed, 32 ignored.
- The component catalog, `--example component_catalog --all-features`: 2 passed, with its pages
  written again.
- Chromium 151 headless, `examples/actions_page` through `run.mjs`: 100 of 100 checks with WebGPU,
  with the portable renderer and with WebGL2.
- Windows UI Automation from a separate process: 32 of 32.
- `cargo check --all-targets` of `cambium`, `cambium-rootstock`, `mandrake`, `cambium-a11y` and
  `cambium-desktop` from Windows for `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`: no
  errors, with the stand-in for the C compiler.
- `cargo check --all-targets` of the app workspaces with these controls and their few lines of
  changes, all 16, no errors: Turnstone 9b43cf99 and its web workspace, Knot bb11690f and
  `knot-document`, Woodshed c3bf02c1 with Hocket, Redshank and Ringdown, Cleromancy 0c577dbc, and
  Isocosm 56966f69 with `cosmograph-host`, `eponym`, `mesocosm`, `shared/isomere` and
  `shared/isometer`, and Graphshell 9f8a502b. Turnstone, Redshank, Cleromancy and Graphshell were
  resolved with every family repository at its newest. Two needed a line under `[patch.crates-io]`:
  `rust-ipns` in Turnstone's web workspace and `gopher-protocol` in Cleromancy.
- Not run: these controls with a screen reader, which takes a person; an open menu or list under a
  finger.

1d8e94ec, which is that part of CF5, on Linux (Fedora 45, x86_64, without a display):

- `cargo test --workspace`: 2,092 passed, the same 3 failed, 32 ignored, in 135 programs.

D4 in Netrender e9620da7, Windows:

- `paint_list_render` with `resource-bundle,replay-cpu,replay-hybrid`, and `netrender` with
  `vello-all`: all passed, 4 ignored. Its new tests compare rounded and blurred shadows of the GPU,
  CPU and hybrid renderers with each other and with what CSS says: at most 0.06 apart from each
  other; from CSS at most 0.07 without a blur, and 0.26 with one, where the mean stays under 0.03.

CF1, CF9, most of CF8 and Cambium's side of D4, with Genet's five commits up to cfd932883a8 on
6ac9dda2634, Inker's fix and Netrender e9620da7, Windows, debug build:

- The test programs of `cargo test --workspace`, one after another: 2,121 passed, the same 3 failed,
  32 ignored, in 117 programs. Genet's own for the seven packages this changes: 801 passed.
- Windows UI Automation from a separate process: 32 of 32.
- The component catalog, `--example component_catalog --all-features`: 2 passed, with its pages
  written again.
- Chromium 151 headless, `examples/actions_page` through `run.mjs`: 111 of 111 checks with WebGPU,
  with the portable renderer and with WebGL2.
- `cargo check --all-targets` of `cambium`, `cambium-rootstock`, `mandrake`, `cambium-a11y` and
  `cambium-desktop` from Windows for `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`: no
  errors, with the stand-in for the C compiler.
- Not run: any of it with a screen reader, which takes a person.

## 2026-12-25

The same landing on e5b217e4, the zoom dial's gestures, with Genet 2dc1c312977, Inker 38cf1d8 with
its fix and popovers that stay inside the window, Windows, debug build:

- The test programs of `cargo test --workspace`, one after another: 2,135 passed, the same 3 failed,
  32 ignored, in 117 programs. Genet's own for the seven packages: 801 passed, 5 ignored.

With Genet's five commits on 540cfd59ce1 instead, before its box alignment:

- The component catalog: 2 passed, with its pages written again.
- Chromium 151 headless, `examples/actions_page` through `run.mjs`: 111 of 111 checks with WebGPU,
  with the portable renderer and with WebGL2.

a7a2c21b, which is that landing, on Linux (Fedora 45, x86_64, without a display):

- `cargo test --workspace`: 2,126 passed, 10 failed, 32 ignored. Three are the same as on Windows.
  Seven of `presentation::wgpu` ran over their five seconds while the machine was busy with other
  work; one at a time, all 9 of that module pass. That makes 2,133.

Click on release, 1e3632a9 on a7a2c21b, Windows, debug build:

- The test programs of `cargo test --workspace`, one after another: 2,151 passed, the same 3 failed,
  32 ignored.

With the controls that were left of CF5, the focus ring, CF7 in Cambium and Tabard, and the rest of
CF8 on top of it, Windows, debug build:

- The test programs of `cargo test --workspace`, one after another: 2,267 passed, the same 3 failed,
  32 ignored, in 121 programs. Among them are the component catalog with its pages, and the catalog
  held against every rule of the checker.
- Chromium 151 headless, `examples/actions_page` through `run.mjs`: 126 of 126 checks with WebGPU,
  with the portable renderer and with WebGL2.
- Windows UI Automation from a separate process: 32 of 32.
- `cargo check --all-targets` from Windows for `x86_64-unknown-linux-gnu` and
  `aarch64-apple-darwin`: no errors, with the stand-in for the C compiler.
- `cargo clippy --all-targets` with Genet 66482c4b, Graphshell 25260bb7 and Scenograph df2013c6 of the
  same evening: no errors.

What builds on it, against this tree, Windows, debug build:

- Turnstone on 0b48461f, with its roster on the new grid: 1,956 passed, one of them by itself after it
  had run over its time limit on the busy machine; 17 ignored. Its Graphshell port: 299 passed. One
  of them had counted on `click()` to leave the button held. One more fails with and without this:
  `extension_queue_conflict_fixture_carries_the_ledgers_verdicts`, whose JSON is checked out with
  Windows line ends.
- `cargo check --all-targets`, no errors: Knot and its `knot-document`, Woodshed, Hocket, Redshank,
  Ringdown, Cleromancy, Graphshell's `host`, Isocosm with its Cosmograph host, Mesocosm, Eponym,
  `isomere`, `isometer`, Turnstone's `ports/graphshell/web`.
- The tests of three more apps: Knot 880 passed, 1 failed, 7 ignored; Cleromancy 335 passed, 1
  failed, 3 ignored; Woodshed 1,805 passed, 11 failed. Knot's test had counted on the click coming
  with the press. Cleromancy's own sheet gave the slider's new box no height. Both follow on their
  mains, 91cacd1 and 3b03cd0. Woodshed's eleven don't come from this. Four are of the app and fail
  the same against a7a2c21b: its search results lie under the fretboard's labels, and three tests
  expect parts or a font size that it no longer has. Seven are of Ringdown's storage, five of them
  because Windows refuses `File::open(path)?.sync_all()` in `usb.rs`.

## 2026-12-26

- 36711564 on Linux (T-PC), debug build: 2,264 passed, the same 3 failed, 32 ignored.
- Turnstone's follow-up, 75f7e6ba, on the newest mains of the whole family, Windows, debug build: its
  tests of the roster, the pointer, the focus ring, the controls and the title bar, 127 passed; its
  port's retained content, 20 passed, 1 ignored.

The checker over the whole window (CF8), the new controls (CF6), the history (CF10) and the rows for
the system's preferences (CF7), on 9c3e4353 with Genet 6bca3c620bc and Netrender 5296b447, Windows,
debug build:

- The catalog as it starts, at 420 and at 1180 px: no faults. The first whole measurement had found 81
  at each width, about half of them mistakes of the checker. A page takes the checker 106 seconds in
  a debug build and at most 180 MB.
- After the merge with the shaped buttons it had two more. A slider half out of view was judged by
  the half in view, which was the checker's mistake. The words of the graph's "Expand" button lay
  over a line of the drawing, 2.82 to 1, so it has a ground of its own now.
- A step with the Tab key laid out part of the page again: 49 ms, and 1.5 s in a table of 40 rows.
  With Genet 6bca3c620bc the ring is only painted again, in under 3 ms.
- The catalog in each of Tabard's six built-in themes, light, dark and both high contrasts, had 5 to
  39 faults, all of contrast. After Tabard's and the controls' corrections it has none in all 24
  looks, at 1180 px.
- The catalog at compact and roomy density, with text at 200%, and from right to left at 420 and at
  1180 px: no faults. At 320 px a graph wider than its place hid three nodes that the Tab key
  reached. It scrolls now, and there are no faults left there either. All of these sizes take the
  checker 152 seconds in a debug build.
- The test programs of `cargo test --workspace`, one after another: 2,469 passed, the same 3 failed,
  34 ignored, in 126 programs. Two of the ignored ones are the catalog in every look and every size,
  which ran by themselves as above. The same on Genet eecd4e588b9, whose shadows and corners are new.
- `cargo check --all-targets` from Windows for `x86_64-unknown-linux-gnu` and
  `aarch64-apple-darwin`, with Pelt and Tabard's workshop: no errors, with the stand-in for the C
  compiler.
- The actions page in Chromium, built for wasm: 126 of 126 with WebGPU, with the portable renderer
  and with WebGL.
- The actions page on Windows, operated through UI Automation from a process of its own: 32 of 32.
- The apps on it, each in a worktree of its own on the newest mains, Windows, debug build. Pelt: 111
  passed, 1 ignored. Turnstone: 1,988 passed, 17 ignored, and one that counts tokens, corrected.
  Cleromancy: 338 passed, 3 ignored, and two of its new tests, corrected; its 158 unit tests pass
  since. Woodshed: its core 379 and its views 356 passed; its desktop app 283 passed, 10 ignored, and
  the same 5 failed as before. Hocket: 105 passed, 3 ignored. Redshank: 108 passed, 1 ignored. Knot,
  its whole workspace: 889 passed, 8 ignored, and 2 failed (`store_bytes`), which compare a JSON file
  that Git gives Windows line ends.
- `cargo check --all-targets` against it on the newest mains: Isocosm, Mesocosm, Eponym, the
  Cosmograph host, isomere, isometer, Graphshell's host, `knot-document`, Ringdown and Turnstone's web
  workspace. No errors.

CF13, the rest of CF7 and CF8, Pelt's keys, and lists and menus that stay in view, on the commit
that adds this section, with Genet c8be5a2e318 and Netrender 5296b447, Windows, debug build unless
it says otherwise:

- The catalog in its 24 themes at 1180 px, and at compact and roomy density, 320 px, with text at
  200% and from right to left at 420 and 1180 px: no faults. The rule for states had found two in
  nine themes, a pressed button of a toolbar and a selected cell of a grid. The rule for what no
  scrolling shows had found sliders, selects, settings, tabs and a table that kept their width in a
  narrow window. From right to left eight cells and headers of the task table's last columns stay
  excused until Genet scrolls there.
- The catalog operated from a process of its own: 18 of 18 through UI Automation on Windows, 22 of
  22 in Chromium through its accessibility tree, with each of the three renderers, 20 of 20 through
  AT-SPI on Fedora 45 in a private headless session, with the desktop's dark look, contrast, motion
  and text size, and 16 of 16 through the accessibility API of macOS 26.5.1. There 2 of the 16 need
  the keyboard, so they fail when another program's window takes it.
- 42 catalogs opened as apps on macOS, three at a time: none says that it has the keyboard while its
  app isn't in front. Several did before.
- The tests of the window host that paint, 20 times over: all pass, and none stands still. With a
  device for each test 2 of 10 runs had stood still in NVIDIA's driver, and with one shared device 3
  of 20 had failed in Genet's readback, which c8be5a2e318 corrects.
- The test programs of `cargo test --workspace`, one after another, on Windows: 2,514 passed, 34
  ignored, in 127 programs, and 1 failed that failed before
  (`release_production_preview_semantics_follow_native_bindings_and_geometry`, Tabard's workshop).
- `cargo test --workspace` on Fedora 45: 2,511 passed, 34 ignored, and the same 1 failed.
- `cargo check --all-targets` from Windows for `x86_64-unknown-linux-gnu` and
  `aarch64-apple-darwin`, with Pelt and Tabard's workshop: no errors, with the stand-in for the C
  compiler.
- The actions page in Chromium: 126 of 126 with WebGPU, with the portable renderer and with WebGL.
  The actions program on Windows through UI Automation: 32 of 32.

The rule for words (CF8) and the survey at each picture of a script, on the commit that adds this
section, with Genet 0cc5ea12ae0 and Netrender 5296b447, Windows, debug build:

- The catalog with all 21 rules in its 24 themes at 1180 px, at compact and roomy density, 320 px,
  with text at 200%, with the spacing of WCAG 1.4.12 at 1180 and 320 px, and from right to left at
  420 and 1180 px: no faults but the waived ones, and each waiver excuses something. The first run
  had found the names of three pane tabs cut off by 21 to 37 px, the words under a range scrubber
  over each other and past its end, its pins 17 px high, and the columns of the interaction history
  over each other from right to left.
- About 100 more of its first findings from right to left were its own mistake: it guessed how wide
  the last letter of a run is. A run ends where the next one on its line begins now.
- The test programs of `cargo test --workspace`, one after another: 2,518 passed, 34 ignored, in
  127 programs, and the same 1 failed.
- The apps on 17de7c45, the landing before this one, each on the newest mains, Windows, debug build:
  Turnstone 2,437 passed, 25 ignored, and 1 failed that failed before (`capture_conflict_fixture`,
  whose JSON file has Windows line ends). Knot 884 passed, 7 ignored, and 2 failed that failed
  before (`store_bytes`, line ends). Woodshed's libraries 1,835 passed, 1 ignored, and 5 failed
  that failed before (`ringdown-session` `patterns::tests`). Its desktop app 282 passed, 10 ignored,
  and 6 failed: 5 that failed before, and `narrow_stage_preserves_graph_width_and_horizontal_scroll`,
  which was right.
- That one: since 4696ac4f a graph swatch scrolled itself, so that in a place exactly as wide as its
  drawing (520 px in Woodshed) it scrolled by the 2 px of its border, and took the first turn of the
  wheel. A part inside its border scrolls now, and nothing does where the drawing fits. A test in
  `touch_and_scroll.rs` has a drawing of 300 px in places of 310, 300 and 160 px.

## 2026-12-28

- Reproduced all 11 Linux failures at `ce7d53af`. All 11 passed after the
  fixes, both separately and in the workspace with `ae30be71` included.
- [Genet 215e5bfb](https://github.com/merely-made/genet/commit/215e5bfb6f69279a8dbf2595c0319cb3f7259aa6)
  gives carets and accessibility the same line boxes as selection. Moving
  inline text preserves its width and height until paint. The two retained
  layout tests still compare every paint command with a fresh layout.
- Tabard checks preview bounds in window coordinates at both widths.
  Regenerating the narrow and regular catalogs changed only the left
  positions of crowded nodes 1, 5 and 9 by 0.000004 px in each.
- On Linux X11 with lavapipe, one CPU and 3 GiB, `cargo test --workspace
  --locked --no-fail-fast` passed 2,570 tests with 34 ignored and a warm
  Mesa cache. Five native window tests and both all-feature catalog tests
  passed separately.
- With a fresh cache, `a_given_back_output_is_painted_over_and_matches_a_new_one`
  exceeded the five-second GPU wait on both the earlier and updated builds.
  Both passed when repeated with the same cache.
- [Genet ff99fbb9](https://github.com/merely-made/genet/commit/ff99fbb9eda1e54221ff898f966c7136ed71ddfb)
  keeps letter positions stable across changes of colour. The first blocking
  draw on a CPU adapter now allows 30 seconds for shader startup by default.
  Later draws and hardware adapters keep the five-second wait.
- With that revision, the same Linux workspace run started with an empty Mesa
  cache and passed 2,570 tests with 34 ignored. Five X11 window tests and both
  all-feature catalog tests passed separately.
- In a fresh process with its own empty cache, the output
  reuse test passed in 7.68 s. A second process using that cache passed in
  1.75 s. Both runs used lavapipe on one CPU.

### 2026-12-28: CF13, on Cambium 5a7db2f8 with local changes

- O-PC, Chromium with Genet 215e5bfb and Netrender 5296b447: all 27 catalog
  and 126 actions checks passed separately on WebGPU, portable and WebGL.
  axe-core 4.14.1, verified against the npm package integrity before use, went
  from eight findings to none on the catalog mirror. The browser named all three
  close buttons, Tab reached Close Map and Delete removed Map and its button.
  The actions page previously compared the shadow against a pixel of the Preferences
  lettering (red 29). Bare ground beside the card gave 250 against 183 in the shadow.
- X-PC, Xvfb with xfwm4, lavapipe, a private session bus and the test settings portal,
  Genet d7f73376: 20 of 20 AT-SPI checks passed. A previous attempt lost the app
  during an AT-SPI lookup. The repeat allowed a longer D-Bus response time and
  retried stale lookups, without repeating actions. Four of five headed tests passed
  on the first run with the XKB library available. `one_core` missed the first frame
  with a cold cache and passed on the repeat.

### 2026-12-29: CF4, CF7, CF8 and CF13, Cambium 5b049b12 with local changes

- X-PC: the baseline and the change to which boxes move together ran the same 66
  labelled steps (the earlier 62 plus the newer steps). Excluding setup, both gave
  624 boxes laid out incrementally and 16,037 in whole layouts, with eight rejected
  scroll batches. On Genet 28ab1d9 the candidate gave 780 and 10,143, with five
  rejected batches. All three had 435 boxes restyled and 1,163 mutations. The last
  comparison includes changes in Genet and cannot isolate the effect of Rootstock.
- Windows: Genet's tests for the containing block of an out-of-flow percentage,
  empty fixed-width content, longest menu line, moving text and table reuse passed,
  including `a_table_that_moves_by_whole_pixels_is_reused`. On X-PC the dialog
  and outside-press checks both failed with the new tests on the baseline. After
  the change all seven popover tests passed.
- O-PC, Genet 28ab1d9: the Windows workspace passed 2,587 tests, 34 ignored.
  The catalog and shaped tabs passed separately on both O-PC and X-PC (5 and 33).
  These cover both ordinary widths, 320 px, larger and more widely spaced text,
  right-to-left layout, themes and densities. X-PC's workspace run passed 2,580,
  failed two and ignored 34 before correcting the shaped-tab control. The other
  failure, Pelt's `livery_child_accessibility_text_values_are_namespaced_stale_safe_and_submit_forms`,
  also failed at the submit click on unchanged 5b049b12 with the same dependencies.
- On Windows UI Automation passed 18 and 32 checks. Chromium repeated 27 catalog
  and 126 actions checks on each of WebGPU, portable and WebGL, including axe-core
  4.14.1 on the catalog. All passed. On X-PC all five headed tests and the 28 web
  mirror tests passed. The catalog passed all 20 AT-SPI checks on a private X
  display with the test settings portal. The macOS result above was not repeated.

#### Application survey

The existing captures and the additional runs use a disposable profile per script.
Equal messages after replacing numbers count once in the fourth column. The last
column counts scripts that reported failure, separately from the checker's findings.

| Application | Scripts | Windows checked | Distinct messages | Occurrences | Scripts reporting failure |
| --- | ---: | ---: | ---: | ---: | ---: |
| Hocket | 5 | 16 | 147 | 1,144 | 3 |
| Redshank | 12 | 56 | 464 | 2,636 | 2 |
| Woodshed | 35 | 152 | 3,641 | 20,904 | 21 |
| Cleromancy | 19 | 118 | 302 | 4,641 | 17 |
| Knot | 29 | 111 | 157 | 2,231 | 13 |
| Turnstone Workshop | 2 | 3 | 68 | 191 | 0 |

Turnstone's first Windows sweep used the scripts and shell from 58b86b71.
Of 373 shell checks, 347 returned findings (345 at captures and both without a
capture). They reported 51,935 occurrences. The short sample at the start of each
report included `MissingEnvelope`. This does not identify every finding. The
remaining 26 checks were not passes: several scripts stopped presenting frames
after tearing out a pane, others needed local page or custody fixtures, and
`session_saving` closed without writing its receipt. Workshop's three captures
above are separate, not shell lint.

Rechecking with Turnstone a79b5e42 plus the D6 changes recovered three checks
in `browsing_trail_native` using loopback pages and one in `session_saving` by
ending the run just after its only capture, before Close. For each script, counting
the run with the most paired checks gives 351 of 373 (349 ordinary captures and
both extra checks), 52,073 reported occurrences. Of 91 shell scripts, 81 reached
every check. Apart from the lint output, 61 reported other failures.

The remaining 22 checks were not reached. Nine scripts stopped presenting after
opening a second window (12 checks); `frame_lens_accessibility` stopped at 40
frames, recording repeated draws without a presentation. In `r1_source_keep_seed`
the inspector still said Ready after waiting 600 frames for Saved, with 10 captures
to go. Clicking the named button instead of looking for a row also failed to save.

#### Turnstone settings

The settings tests passed on X-PC and O-PC (147 each), and again on Windows
after merging 5f601e84. This kept the assertions on the adaptive Map toggle.
In an empty Windows profile, selecting Reduced and applying it kept contrast
and text size on the system setting and stored the motion override. The three
captures before selection, before Apply and afterwards were nonblank.

#### 2026-12-29: Turnstone D7 and D10, O-PC

Turnstone 1f96e06d restored presentation in both windows and hit testing on
the Inspector overlay. Ten native scripts ran again, with the ten-second
presentation guard in place. Their 32 checks included all 12 missing
second-window captures and all 10 missing source captures. Each had its
own two markers around the lint report, then the named capture and a
nonblank presentation receipt. The 22 recovered checks reported 1,570
occurrences.

Combined with the earlier runs, selecting one complete receipt per script:

| Checker | Scripts | Checks reached | Findings | Scripts with other failures |
| --- | ---: | ---: | ---: | ---: |
| Native shell | 91 | 373/373 (371 pictures and two extra checks) | 53,561 | 53 |
| Workshop CF8 (earlier run) | 2 | 3/3 | 191 | 0 |

The full original runs are retained. On the 200% desktop the floating-pane
script needed its pointer positions on the current headers. The workbench
used a loopback page. In the primary frame a click on Roster exposed the Map
tab for the original focus action. The compact lens had no visible divider
for the increment request. The no-wallet control refused to save; Graphshell's
synthetic private-workshop fixture permitted five real saves and Turnstone
refused both stale requests. Three search assertions still expected the old
suggestion list without the web row. Those three assertions and the divider
request are the four other failures among the ten selected reruns.

See `Code/testing/cambium/2026-12-28-cf/turnstone-coverage.json` and
`Code/testing/turnstone/2026-12-29-d10/` on O-PC. The latter holds
`before.json`, `recovered.json`, `other.json` and `verify.py`. The archived
Turnstone architecture receipt identifies the binary and native controls.

## 2026-12-29: D7 Workshop follow-up

Fresh O-PC Turnstone run at 6df1da04 with Cambium 5b049b1. CF8 counted
61 reports at `frame_fonts_editor`, 65 at `workshop_authored` and 65 at
`workshop_narrow`. Both child scripts passed their own assertions. The
191 reports repeat five defects across controls, actions and widths:

| Cause | Reports |
| --- | ---: |
| Focus mark against the wrong surface (156 frame, 6 graph) | 162 |
| Divider in place of a field edge (15 single line, 2 multiline) | 17 |
| Missing inherited language | 3 |
| Colour sample offering Click and Focus | 6 |
| Name on the generic code container | 3 |

All five reproduced with the native Workshop hooks. CF8 and its thresholds
are unchanged. With the fixes, `cargo test -p tabard-workshop --features
native-host --lib --tests` passed 86 tests (3 ignored), including unwaived
conformance at both widths. `cargo test -p cambium --test instrument -p
cambium-desktop --test catalog_conformance` passed 5 (2 ignored).
O-PC: `Code/testing/turnstone/2026-12-29-shell-workshop/` holds
`before/workshop/`, `workshop-native-red.log`, `workshop-final.log` and
`instrument-check.log`. The post-update consumer run belongs in Turnstone.

## 2026-12-30: D7 native lint visibility

O-PC, `Code/testing/turnstone/2026-12-30-servo-bounds/`. The new
`geometry_follows_visibility_across_tree_joins` test failed on the original
checker (`planted.log`). With visibility carried through the composed walk,
`cargo test -p uxtree -p cambium-a11y --lib` passed 113 tests with the
timing probe ignored (`lint-suite.log`). The test hides and restores a
guest, checks a missing label and bounds on visible content, makes the
mount interactive and plants envelope and route faults in hidden content.
The native mixed-view run is in Turnstone's architecture receipt.
