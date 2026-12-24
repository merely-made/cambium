# Touch, scroll, and scrollbar input stack

**Status (2026-12-23):** in progress. Plan drafted and rulings D1–D5 accepted.

**For:** Establishing touch scrolling and gestures, cursor-synced non-passive web wheel routing, painted and interactive overlay scrollbars, and keyboard container scrolling as one shared capability in `cambium-rootstock`, consumed uniformly by `cambium-web` (`cambium-genet-web-host`), `cambium-desktop` (`cambium-genet-winit-host`), and any future mobile host.

Receipts from this plan's runs go to `archive_docs/receipts/2026-12-23_touch_and_scroll_stack_plan_receipts.md`, never into this plan.

## Architectural boundary

- Single owner in `cambium-rootstock`: touch gesture recognition (slop, tap synthesis, pan, scroll chaining, momentum coasting), scrollbar geometry/painting/dragging, wheel cursor sync, and keyboard scroll fallback live in `cambium-rootstock` over `OwnedLayout`'s `element_scroll` and `viewport_scroll` planes.
- Thin adapters in `cambium-web` and `cambium-desktop`: hosts translate DOM or Winit 0.31 events into Rootstock's platform-neutral input API and forward frame timestamps. Hosts hold no gesture state machines.
- CSS `touch-action` governs whether a touch contact pans or drives direct pointer capture. Cambium controls already author `touch-action: none` on draggable controls (`resize_handle.rs`, `controls.css` `.reorder-item`, `graph_canvas.css` `.graph-canvas-swatch-node`).
- Dependency direction stays one-way: `applications -> Cambium -> Genet`. Products (such as Woodshed) inherit touch, scrollbar, and keyboard scrolling without product-specific scroll workarounds or site CSS hacks.

## Decisions

### touch_and_scroll_stack D1: Overlay scrollbars (Mark, 2026-12-23)

"Overlay is fine." Scrollbars paint as overlays without consuming layout width or height, pairing with `ScrollbarFade` and preserving existing container layout geometry.

Links: area scrollbars · governs crates/cambium/cambium-rootstock/src/owned_layout/painting.rs · summary overlay scrollbars with no layout reflow

### touch_and_scroll_stack D2: Subtle scrollbar thumb on hover over scrollable containers (Mark, 2026-12-23)

"Number two, a subtle thumb on hover over a scrollable container is cool. That sounds good." Scrollable containers show a subtle overlay thumb when hovered, brightening to full opacity while scrolling or dragging and fading back after `SCROLLBAR_HOLD + SCROLLBAR_FADE`.

Links: area scrollbars · governs crates/cambium/cambium-rootstock/src/owned_layout/painting.rs · summary subtle thumb on container hover, full opacity on scroll or drag

### touch_and_scroll_stack D3: Jump-to-click default on scrollbar track, Shift+Click page-step (Mark, 2026-12-23)

"I accept all the recommendations except I would make jump to click default and page step towards click with shift click." Clicking an overlay scrollbar track outside the thumb jumps directly to the clicked scroll ratio; `Shift+Click` steps one page toward the click target.

Links: area scrollbars · governs crates/cambium/cambium-rootstock/src/input.rs · summary track click jumps to position by default; Shift+Click page-steps toward click

### touch_and_scroll_stack D4: Touch-pan inertia enabled by default, disabled under reduced motion (Mark, 2026-12-23)

"Enable by default for touchpads disabled under reduced motion. That's fine." Touch-pan release coasts with momentum by default and skips coasting when reduced motion is active; wheel input remains direct because OS and browser wheel streams already carry trackpad inertia.

Links: area touch-input · governs crates/cambium/cambium-rootstock/src/input.rs · summary touch-pan inertia enabled by default and disabled under reduced motion

### touch_and_scroll_stack D5: Expose CSS `touch-action` in Genet before Phase 2 (Mark, 2026-12-23)

"Number five. Yes, accepted." If Genet's `StylePlane::computed_style` does not expose `touch-action`, add standard CSS `touch-action` parsing and computed-style resolution in Genet rather than introducing a parallel attribute in Cambium.

Links: area touch-input · governs genet/components/genet-livery · summary expose standard CSS touch-action in Genet for Rootstock touch routing

## Phases

### Phase 1: Web wheel cursor sync and explicit non-passive listeners

- Add `MountLifetime::listen_with_options` in `crates/cambium/cambium-genet-web-host/src/lifetime.rs` using `web_sys::AddEventListenerOptions` (`passive = false`) for listeners that call `prevent_default()`.
- Update `crates/cambium/cambium-genet-web-host/src/events.rs` so `"wheel"` updates `host.s.cursor` from `local(&c, e.client_x(), e.client_y(), host.ui_zoom())` before invoking `host.wheel(dx, dy)`.
- Set `touch-action: none` on the mounted `<canvas>` during mount and restore the prior inline value on `MountLifetime` disposal.
- Done when: Rootstock/web tests confirm wheel-without-prior-pointermove scrolls the container under `(client_x, client_y)`, non-passive listener options attach and detach cleanly (`listener_removal_failures == 0`), and `cambium-web` checks pass for both native test and `wasm32-unknown-unknown` targets.

### Phase 2: Shared touch gesture and momentum engine

- Expose `touch-action` in Genet's computed style plane if missing (D5).
- Add platform-neutral touch entry points on `Host` in `cambium-rootstock` (`touch_start`, `touch_move`, `touch_end`, `touch_cancel`) and a dedicated touch gesture module:
  - Intersect effective CSS `touch-action` (`auto`, `none`, `pan-x`, `pan-y`, `manipulation`) along the ancestor chain up to the nearest scrollable container.
  - Route `touch-action: none` directly to pointer capture (`pointer_down` -> `pointer_move` -> `pointer_up`) with no slop delay.
  - Hold pan-capable contacts in `Pending` until movement exceeds the slop threshold (`8.0` logical px): lift within slop synthesizes a tap (`pointer_moved`, `click`, `release`); movement past slop enters `Panning` with axis filtering, scroll chaining to ancestor scroll containers at bounds, `ScrollbarFade::note`, and velocity sampling.
  - Multi-touch cancels active single-finger tap/pan cleanly.
  - On pan release above velocity threshold, enter `Coasting` (D4), advancing from frame timestamps in `prepare_frame` / `redraw_at` (`animating = true` while moving), cancelling immediately on the next `touch_start`, `click`, `wheel`, `cancel_pointer`, or bound contact, and skipping coasting when reduced motion is active.
- Wire both hosts onto Rootstock's touch entry points:
  - `cambium-genet-web-host/src/events.rs`: route `PointerEvent` with `pointer_type() == "touch"` to `touch_*`.
  - `cambium-genet-winit-host/src/lib.rs`: route Winit 0.31 `PointerSource::Touch` and `ButtonSource::Touch` to `touch_*`, and add harness touch helpers.
- Done when: Rootstock unit tests pass for tap-vs-pan slop, scroll chaining, `touch-action: none` direct drag, momentum coasting and interruption, reduced-motion disablement, and multi-touch cancellation; desktop harness and `wasm32` build pass.

### Phase 3: Painted and interactive overlay scrollbars

- Add a single-source-of-truth scrollbar geometry module in `cambium-rootstock` computing vertical and horizontal track/thumb rects (minimum thumb length `28` logical px) for overflowing elements and the document viewport.
- Implement `OwnedLayout::append_scrollbars` in `crates/cambium/cambium-rootstock/src/owned_layout/painting.rs` (D1), showing a subtle thumb when the cursor hovers a scrollable container and full opacity during scroll or drag, fading after `SCROLLBAR_HOLD + SCROLLBAR_FADE` (D2), styled via `--cambium-scrollbar-*` control tokens with safe fallbacks.
- Add scrollbar hit-testing and interaction in `cambium-rootstock`:
  - Hovering a scrollbar track refreshes `ScrollbarFade`.
  - Dragging a thumb scrolls proportionally without firing underlying DOM clicks or text selection.
  - Clicking a track outside the thumb jumps directly to the clicked ratio; `Shift+Click` page-steps toward the click target (D3).
  - Respect `input_layout_is_displayed()` and drive redraws until scrollbar fade finishes.
- Done when: Rootstock and `cambium-desktop` harness tests verify paint emission, thumb geometry, hover reveal, thumb drag, track jump-to-click, Shift+Click page-step, and fade completion.

### Phase 4: Keyboard container scrolling

- In `crates/cambium/cambium-rootstock/src/input/keyboard.rs`, handle unclaimed `PageUp`, `PageDown`, `Home`, `End`, `Space` / `Shift+Space`, and arrow keys when neither `key_intercept`, `zoom_chord`, a focused text field, nor a widget's `prevent_default()` consumes them.
- Guard interactive control roles (such as buttons, checkboxes, comboboxes, textboxes) so `Space` does not scroll while activating a control.
- Resolve the target scrollable container from `runner.focus()` ancestors, falling back to the hovered scrollable container and then the document viewport.
- Done when: Rootstock and desktop harness tests verify container scrolling for `PageDown`/`PageUp`/`Home`/`End`/`Space`/arrows without breaking text editing, button activation, or widget handlers.

### Phase 5: Woodshed verification and cross-repo alignment

- Run Woodshed desktop `layout_tests` plus new touch-pan, scrollbar-drag, and keyboard-scroll coverage against Stage, Catalog, Set, Rehearsal, and Settings.
- Build `woodshed-web` (`wasm32-unknown-unknown`) and verify live scrolling in desktop and mobile/touch browser modes.
- Link this plan from `woodshed/design_docs/2026-11-03_genet_host_cross_platform_plan.md` and note remaining mobile-host seams (lifecycle, IME, safe areas, native audio/storage).

## Findings

- **2026-12-23 (stack audit):** `cambium-genet-web-host/src/events.rs` routes only `pointerdown`, `pointermove`, `pointerup`, `pointercancel`, and `wheel`; `wheel` does not update `host.s.cursor` and `lifetime.rs` attaches listeners without `{ passive: false }`. `cambium-genet-winit-host/src/lib.rs` matches only `PointerSource::Mouse`. `cambium-rootstock/src/owned_layout/painting.rs` defines `append_scrollbars` as an empty stub. `genet` has no `touch-action` CSS property handling yet.
- **2026-12-23 (single-line text inputs & overlay scrollbars):** `single_line_field.rs` caught that a ~24 px tall single-line `overflow-x: auto` text box had its click target intercepted by a bottom overlay scrollbar. `owned_layout/scrollbars.rs` now enforces `SCROLLBAR_MIN_CROSS_AXIS = 40.0` and excludes `<input>` and single-line `[role=textbox|searchbox]` controls (matching browser behavior).
- **2026-12-23 (touch pan origin anchoring):** Panning and coasting must hit-test at the touch gesture's `origin` rather than the finger's drifted coordinate so dragging past a container or viewport edge continues scrolling and chains cleanly to ancestor scroll containers.

## Progress

- 2026-12-23: Plan created with rulings D1–D5.
- 2026-12-23: Landed D5 (`TouchAction` CSS property in `genet/components/livery`; 67/67 tests passed across `values`, `property_space`, `consumed_set`, and `cssom`).
- 2026-12-23: Landed Phases 1–4 across `cambium-rootstock`, `cambium-web`, and `cambium-desktop`: non-passive web listeners + `wheel_at` cursor sync + canvas `touch-action: none` restoration; shared Rootstock touch pan/slop/inertia engine with `touch-action` enforcement and Winit 0.31 + DOM touch routing; painted and draggable overlay scrollbars (hover reveal, jump-to-click default, Shift+Click page-step); unclaimed keyboard container scrolling. Verified `cambium-rootstock` (276/276), `cambium-web` native (21/21) and `wasm32-unknown-unknown` check, and `cambium-desktop` (`lib` 25/25, `touch_and_scroll` 8/8, `single_line_field` 8/8, `input_routing` 20/20, `scroll_request` 11/11, `click_on_scroll` 8/8, `caret_follow` 4/4).
- 2026-12-23: Landed Phase 5 verification in Woodshed: added Stage touch-pan/inertia and Settings scrollbar-drag/track-jump/Shift+Click/keyboard-scroll tests to `woodshed-genet/src/layout_tests.rs` (both pass alongside all existing scroll tests; 31/34 pass with 3 unrelated pre-existing layout/selector failures) and built `woodshed-web` (`wasm32-unknown-unknown`) cleanly against local `cambium` + `genet`. Live `mer3ly.net` deployment refresh remains separate.
