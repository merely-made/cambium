# Component catalog acceptance surface

**Revised 2026-12-26:** rows for the controls of the conformance plan's CF5, CF6, CF7 and CF10, and the checker below.

**Revised 2026-12-14:** commands run from the Cambium workspace root, the hosted-CI claim is replaced by the local-checks rule, and the
components the catalog does not cover yet are listed.

`crates/cambium/cambium/examples/component_catalog.rs` is both a renderable catalog and
an executable acceptance test. It is the first place a new Cambium component
should appear.

The ordered expansion and promotion rules live in
`2026-07-15_component_catalog_growth_plan.md` (`mere/design_docs/archive_docs/2026-10-06_completed_plans/2026-07-15_component_catalog_growth_plan.md`).

## Covered contracts

| Family | Acceptance evidence |
| --- | --- |
| Button, checkbox, switch | Pointer activation, keyboard activation, state rebuild, ARIA state |
| Shaped button | Ordinary, primary and toolbar kinds at rest, hovered, held, focused, selected and disabled; pointer activation; a disabled one does nothing. `cambium-desktop`'s `tests/shaped_button.rs` covers the look a theme sets, the press, the area that can be pressed and contrast |
| Shaped tabs | A panel whose edge climbs around the selected tab: with a disabled tab, close buttons and an unsaved mark, long names, and vertical tabs, which keep the ordinary look; pointer activation and closing. `cambium-desktop`'s `tests/shaped_tabs.rs` covers the contour a theme sets, the slide, the states, the corners, scrolling, right to left and the focus ring |
| Hover target | Enter, Move, and Leave routing through the retained message path |
| Radio group | One selected item, accessible group name, arrow-key selection |
| Select | Combobox state, End selection, Escape dismissal |
| Slider | Accessible value and configurable PageUp step; with a unit, with names, upright, from the right, and out of use; the range scrubber with its pins |
| Text fields | Single-line editing, multiline structure, styled runs |
| Form fields | Label, help, and an error that is announced and named by its field; required, out of use, and what each is for (`autocomplete`) |
| Numbers, a search and a password | Arrow and Page keys, buttons, limits, a unit and a number written the way the person's language does; a search that can be cleared; a password that can be shown |
| Finding and picking | A list box with one or several chosen, a combo box that narrows its list while a person types, a date with its calendar, the command palette, a link |
| Progress and messages | A bar that knows how far it is and one that doesn't, a meter, notices that go by themselves and wait while a person reads them, a dialog that asks for a name, one that asks before something is deleted, a tooltip |
| Interaction history | What was done to a window, how, and what came of it; details kept only while a person says so |
| Pane shell and settings form | Header/context, `setting_row` per provider spec (draft-local text/number/toggle/choice controls, per-row Apply carrying the edited `SettingValue`), empty/error/unavailable states, and a nested Frisket frame whose events leave the tree authoritative |
| Command surfaces | One model rendered as palette, picker, and positioned context menu; pattern-specific roles, disabled reasons, shared navigation, and depth-one submenus |
| Action list compatibility | Existing API delegates to the command palette engine |
| Selection bars | Shared roving focus rendered as linked tabs, a single-select segmented control, and multi-select filter chips |
| Reorderable list | Keyed rows with pointer capture, keyboard move mode, direct Alt+Arrow movement, cancellation, drop indication, and application-owned persistence |
| Disclosure family | Shared disclosure control composed as a plain disclosure, semantic accordion, and recursively navigable tree |
| Summary body | One labelled record body reused in card, compact-row, and accordion-panel contexts |
| Overlay surface | Edge-aware placement, dialog semantics, outside-click dismissal, passive Escape routing |
| Detail popover | Hover preview, click-pinned interactive detail, Escape dismissal, and trigger focus return |
| Dividers and resize handle | The line between two parts, upright and level, and a corner; by drag, by two presses, by key and by a request for a value |
| Tree and toolbars | A tree in which several items can be selected; a toolbar along a line and an upright one, each with one Tab stop |
| Data grid | Grid/row/header/cell semantics, keyboard-sortable headers, and bounded DOM rows for a 10,000-row model; rows to select with controls in their cells, rows under headings, cells to select |
| Preferences | What the system says, and the rows with which a person chooses otherwise for the catalog (`preference_rows`, each a `choice_row`: radio buttons that count at once) |
| Graph-canvas swatch | Shared graph paint path, native node targets, click/hover routing, selected/focus state, expand action |
| Component boundary | Counter with component-owned count: clicks mutate local state, a parent prop change reconciles without resetting it, a typed Report event lowers into catalog state, unmount drops the local state and remount reinitializes, caller-owned probe id on the root |
| Sprigging leaves | Five catalog leaf elements, retained registry entries, paint commands, clean repaint gate |
| Retained lifecycle | Self-replacing focused and pointer-captured controls retire stale handles before the next dispatch |

Not in the catalog on 2026-12-26, though present in `cambium/src`: the
projection table, title bar, status bar, scope navigation, paged list,
sectioned list and persona picker. By the addition rule below they are not
catalog-complete.

The companion CSS is application-owned and uses custom properties. It includes
visible focus, disabled, selected, editor, menu, grid, and leaf states so a
visual host can expose structural regressions immediately.

## Commands

Run from the workspace root. The executable headless contract:

```sh
cargo run -p cambium --example component_catalog --all-features
```

Run it through the test harness:

```sh
cargo test -p cambium --example component_catalog --all-features
```

There is no hosted CI. GitHub Actions stay off for development repositories
and locks are untracked, so `--locked` no longer applies (`Code/AGENTS.md`).
The example test is part of `cargo test --workspace --all-features
--all-targets` run locally. A workflow file left at
`crates/cambium/.github/workflows/ci.yml` predates the move, still names
the removed `cambium-nematic`, and is not at the repository root, so it does
not run.

The example also writes the two HTML fixtures under
`crates/cambium/cambium/tests/fixtures/` when run with
`-- --write-receipts`, and its test compares them byte for byte.

`cambium-desktop`'s `tests/catalog_conformance.rs` lays the catalog out at both
widths and holds it against WCAG 2.2 and ARIA (CF8 of the conformance plan). A
fault that has to stay is waived there, with its reason. `tests/catalog_by_name.rs`
goes through the catalog by role and name, as `component_catalog.scn` says, and
checks what opens or changes on the way (`conforms in <control>`).

## Addition rule

A new reusable component is catalog-complete when:

1. the catalog renders its normal and meaningful alternate states;
2. the headless contract asserts its semantic attributes;
3. one pointer or keyboard path proves its state or action routing;
   `component_catalog.scn` operates it by role and name and checks each state
   that this brings up;
4. the theme exposes its focus, selected, disabled, or error state as relevant;
5. the example still packages with the `cambium` crate.

Genet's layout, paint-list integration, platform input, and final AccessKit tree
remain provider-side acceptance work. The catalog checks Cambium's DOM contract
and Sprigging's portable paint output without duplicating those engine tests.
