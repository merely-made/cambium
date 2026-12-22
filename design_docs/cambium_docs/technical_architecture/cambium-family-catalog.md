# Cambium family catalog

**2026-12-21.** The workspace has 20 members and one excluded dialog fork.
`scenograph` and `scenomise` moved to `merely-made/scenograph`.
The [component catalog](component-catalog.md) covers control acceptance.
Graphshell owns the four application views, Incipit, Cartography and the
contract root. The handoff is recorded in `graphshell/design_docs/archive_docs/2026-12-14/2026-12-13_cambium_split_plan.md`.

## 1. Crates in the family

| Package | Source | Role |
|---|---|---|
| `backstep` | [crates/cambium/backstep](../../../crates/cambium/backstep) | An editor's ephemeral state: snapshot undo with keyed coalescing and a saved marker, a host-implemented clipboard contract, and linear back/forward navigation. |
| `cambium` | [crates/cambium/cambium](../../../crates/cambium/cambium) | A Meristem backend and application toolkit for Genet |
| `cambium-a11y` | [crates/cambium/cambium-winit-a11y](../../../crates/cambium/cambium-winit-a11y) | AccessKit hosting for genet-backed Cambium applications on winit |
| `cambium-desktop` | [crates/cambium/cambium-genet-winit-host](../../../crates/cambium/cambium-genet-winit-host) | The single-root Cambium desktop host: winit lifecycle, Livery/Buckram layout and paint, input routing, and AccessKit sync over one GenetAppRunner |
| `cambium-dialog` | [support/patches/light-file-dialog](../../../support/patches/light-file-dialog) | Local dialog fork, excluded from workspace membership. |
| `cambium-embed` | [testing/cambium-embed](../../../testing/cambium-embed) | Probe: Cambium scenes embedded in a caller-owned egui or iced toolkit, over cambium-rootstock's public surface |
| `cambium-rootstock` | [crates/cambium/cambium-rootstock](../../../crates/cambium/cambium-rootstock) | The stock a Cambium application host is grafted onto: input vocabulary, routing, layout, paint, and accessibility, with no event source of its own |
| `cambium-web` | [crates/cambium/cambium-genet-web-host](../../../crates/cambium/cambium-genet-web-host) | The browser event source for a Cambium application host: DOM events and a canvas, grafted onto cambium-rootstock |
| `cambium-winit` | [crates/cambium/cambium-winit](../../../crates/cambium/cambium-winit) | winit input translation for Cambium applications |
| `control-tokens` | [crates/cambium/control-tokens](../../../crates/cambium/control-tokens) | Control tokens for stylesheets: a token table as data, the rule that keeps a sheet to its tokens, and the build step that checks and expands it |
| `mandrake` | [crates/cambium/mandrake](../../../crates/cambium/mandrake) | The scenario lane for a Cambium document host: ticks a taproot scenario per presented frame, arms captures, writes PNGs and one JSON receipt, checks pixels, accounts cost, and sets the exit code, behind a Product trait each app implements |
| `mere-surface-api` | [crates/system/mere-surface-api](../../../crates/system/mere-surface-api) | Old name of surface-api, kept so dependents that name mere-surface-api keep building. Re-exports surface-api; delete once no sibling names it. |
| `meristem` | [crates/cambium/meristem](../../../crates/cambium/meristem) | The reactive diff and message core of the Cambium GUI toolkit |
| `pelt-core` | [ports/pelt/core](../../../ports/pelt/core) | Window-neutral retained-session controller for the Pelt reference browser. |
| `pelt-desktop` | [ports/pelt/desktop](../../../ports/pelt/desktop) | Pelt's desktop shell: the winit/wgpu present stack and the engine lanes behind it. |
| `projection-editor` | [crates/cambium/projection-editor](../../../crates/cambium/projection-editor) | Editing a projection or its presentation rules: Scenograph's drafts wrapped with undo, panels and saving. No GUI dependency. |
| `sprigging` | [crates/cambium/sprigging](../../../crates/cambium/sprigging) | Retained custom-paint leaves and arrangement helpers for Rust GUI hosts |
| `surface-api` | [crates/system/surface-api](../../../crates/system/surface-api) | Application host contracts above Genet: the settings projection and product surface admission vocabulary. Formerly mere-surface-api. |
| `tabard` | [crates/system/tabard](../../../crates/system/tabard) | Shared theme-authoring library: Tinct seeds in, typed DTCG design tokens and Livery CSS custom-property stylesheets out. |
| `tabard-workshop` | [ports/tabard/workshop](../../../ports/tabard/workshop) | Tabard's reusable appearance workshop surface and authored-theme workflow |
| `uxtree` | [crates/forme/uxtree](../../../crates/forme/uxtree) | Portable a11y / automation tree for the Mere browser — projects mere structural elements into AccessKit nodes. |
| `workbench` | [crates/cambium/workbench](../../../crates/cambium/workbench) | Reusable split-and-tab workspace organization for Genet hosts. |

## 2. Modules inside `cambium`

### 2a. Runtime (base)
runner 2.5k, composition 1.1k, composition_scheduler 0.7k (+0.3k tests), retained_composition 3.6k, retained_mount 0.7k (uses workbench), reactive_diagnostics 0.5k, component 0.8k, context 0.6k, element, event, events, propagation, focus, focus_request, focusable, key, keyed, pointer, hover, wheel, splice, pod, value, portable, face, file, multi 0.6k (one state, N windows), surface 1.1k (uses surface-api, see 2c).

### 2b. Controls (base)
The merged tree also has `control_sheets` (compiled styles and token lookup)
and `control_token_settings` (typed settings rows and overrides). Cambium
uses [control-tokens](control-tokens.md) at build time and at runtime.

controls 2.2k (uses genet-text), radio, select, slider, range_scrubber, styled_field (tinct), text, menu, disclosure 1.1k, summary_body, overlay, overlay_surface, popover, detail_popover, detail_panel, action_list, optional_action, command_surface (hest), command_menu_bar, selection_bar, reorderable_list, sectioned_list, paged_list, grid 1.1k, tabs (workbench), split, resize_handle, status_bar, status_note, title_bar, shell, tags, validation_finding, scope_field, focus_card, editor, block_editor, arrangement, fold_projection, reading_find, reading_toolbar, frisket 1.4k + frisket_presentation + forme_swatch + workspace 1.0k + workspace_chrome (all workbench).

### 2c. Domain-bound modules
| Module | Lines | Binds to | Gate today |
|---|---|---|---|
| projection_table | 2.3k | sceno, scenograph, scenomise; graphshell-client for the frozen form | `frozen-table` gates only the graphshell-client part |
| opened_link | 0.7k | sceno, scenograph, scenomise | none |
| graph_canvas | 3.7k | sceno (via sprigging canvas) | none |
| atlas | 0.6k | sceno | none |
| backdrop_scene | 0.3k | sceno-backdrops | none |
| setting_row, setting_row_managed*, setting_row_session | ~2.3k with tests | surface-api | none |
| surface | 1.1k | surface-api (type-erased product runners) | none |
| persona_picker | 0.3k | dramatis, identity | `persona-picker` |
| highlight | 0.4k | illume, tinct | `highlight` |
| scope_navigation | 1.5k | hodograph | none |

After the rulings in section 3, every row here except projection_table's frozen form, persona_picker and highlight counts as base; the table records what each binds to. About 13k of cambium's 54.7k lines bind to a domain crate. Of the domain deps, only graphshell-client, dramatis and illume are gated.

## 3. Rulings and research (2026-12-07)
1. **sceno and scenograph are shared vocabulary (markik).** They count as base. graph_canvas, atlas, opened_link, backdrop_scene and projection_table's scene parts stay in `cambium`; only projection_table's frozen form (graphshell-client, behind `frozen-table`) is domain. Treat the Scenograph crates as base too.
2. **surface-api (was mere-surface-api) is product-neutral.** Renamed 2026-12-07. It lives at `crates/system/surface-api`, and its only dependency is workbench (for `SettingsRef`). It holds two contracts and does not let an app present a mere or reach a reservoir:
   - `settings`: a settings projection (`SettingSpec`, `SettingControl`, `SettingsProvider`) plus an opt-in compare-and-commit form (`RevisionedSettingsProvider`). The product owns values and storage; a host renders the projection.
   - `surface`: a data-only descriptor for discovering and admitting a product surface (`SurfaceDescriptor`, `SurfaceSourceShape`, `SurfaceAvailability`), frozen as v1 on 2026-08-26.
   Users across the two trees: cambium, cambium-a11y, system/settings-wit, pelt desktop.
   Class: base contract. The setting_row group and `surface` stay in `cambium`.
3. Still open: hodograph (scope_navigation) and hest (command_surface) are small shared crates. Proposal: base, the same reasoning as sceno.

## Importers and contract boundary

Consumers select packages by name from `https://github.com/merely-made/cambium.git`
on `main`. Use `surface-api` for surface and settings contracts. The old
`mere-surface-api` package only re-exports it. Keep the shim until synthesis
has absorbed the migration and fresh consumer graphs, including registry
patches, are clear. See the [closeout plan](../implementation_strategy/2026-12-14_split_closeout_plan.md).

`cambium` takes `sceno`, `sceno-backdrops`, `scenograph` and `scenomise` from
`https://github.com/merely-made/scenograph.git`. Use the same source for every
scene crate in a consumer.
The default toolkit excludes Incipit and Mere. Only `frozen-table` enables
the Graphshell client for the frozen realization. Check normal and build
dependencies separately from tests; the self dev-dependency enables the feature.
