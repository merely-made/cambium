# Paper and ink for unstyled pages and Reader, from Tabard

**Status (2026-12-15): complete.** Turnstone 7001a15c integrates Tabard, Workshop's shared Reader mapping, Inker, Pandect and Genet's page defaults. See Progress and the [test results](../../archive_docs/receipts/2026-12-10_paper_fallback_plan_receipts.md).
Genet owns the page engine and all three iframe compositors; this plan covers its consumers.

This is one of two plans (D16). Genet's `design_docs/2026-12-14_page_defaults_plan.md` holds the
page engine's half. Turnstone needs that work, Tabard (here), Inker's live theme setter and
Mere's Pandect settings before integrating.

## Outcome

In a Turnstone tile, a web page that sets no colour of its own on its root or body is drawn on the
person's theme: the theme's surface colour as paper and its text colour as ink, in light, dark and
both high-contrast modes. Standalone plain text follows the same switch. Reader pages use the same paper and ink, with the theme's own link and
quote colours. Each has a row in Appearance. Gopher and Gemini pages keep their per-site colours.
A page that styles itself is untouched.

## Decisions

Answered by Mark on 2026-12-14 on decision cards, in this order. Each entry gives what was asked,
what else was offered, the answer in the card's words, and what follows.

- **D1. The plan is filed in Cambium (Mark, 2026-12-14).** Asked which repository holds this plan
  now that Tabard has left Graphshell, and offered Turnstone or Genet, Mark chose "Cambium".
  Links: area theming · draws on turnstone:graphshell-synthesis D50 · summary the paper fallback plan lives in Cambium, with Tabard
- **D2. The pair lives in Tabard only (Mark, 2026-12-14).** Asked where the paper and ink pair
  lives, and offered a sibling struct in Tinct or two new fields on Tinct's `Palette`, Mark chose
  "Tabard only". `PaperInk` sits beside `ModePalette`. Tinct does not change and has no release.
  Links: area theming · summary paper and ink are a Tabard value; Tinct's sixteen roles do not change
- **D3. The pair is derived from each theme's neutral seed (Mark, 2026-12-14).** Asked what the
  values are, and offered fixed constants per mode or an authored seed per theme, Mark chose
  "Derived from each theme's seed". The paper follows the person's theme and differs per theme.
  D12 says which derived colours.
  Links: area theming · summary paper and ink follow the theme's neutral seed under the mode
- **D4. Genet gets a separate input for what an undeclared page resolves to (Mark, 2026-12-14).**
  Asked how light or dark reaches an ordinary web page, and offered setting the page's preferred
  scheme alone (every undeclared page goes dark) or writing the active pair into the light slots (no
  page ever sees a dark preference), Mark chose "A separate Genet input". Built by the Genet plan as
  its D1.
  Links: area theming · summary the preferred scheme follows the mode and Genet resolves color-scheme normal from a separate input
- **D5. Turnstone sets the pair on each session (Mark, 2026-12-14).** Asked how Turnstone hands the
  pair to the page engine, and offered an engine option at registration with or without session
  setters, Mark chose "Set it on each session". One code path and no Pelt change. If a first frame
  shows Genet's default before the pair arrives, the engine option comes back to Mark (Phase 4).
  Links: area theming · summary Turnstone sets page colours on each session after spawn and on every change
- **D6. A page with no colour on its root or body counts as unstyled (Mark, 2026-12-14).** Asked
  which pages take the pair, and offered the pair filling whichever of text and background a page
  leaves unset, with or without a switch per content type, Mark chose "No colour on root or body".
  A partly styled page keeps Genet's white and black. Built by the Genet plan as its D3.
  Links: area theming · summary only a page with no colour of its own on root or body takes the pair
- **D7. One on-off row in Appearance (Mark, 2026-12-14).** Asked whether paper and ink on unstyled
  pages gets a setting, and offered no setting or following the reading preferences, Mark chose "One
  on-off row in Appearance". Off means Genet's white and black.
  Links: area theming · summary unstyled pages follow the theme behind one Appearance toggle
- **D8. High-contrast modes derive their own pair; Custom uses the dark one (Mark, 2026-12-14).**
  Asked what high-contrast and custom modes give unstyled pages, and offered no pair in high
  contrast or the base mode's pair, Mark chose "Their own derived pair". `HcLight` and `HcDark` each
  have a pair held to 7:1 by a test. `Custom` uses the dark pair, Tabard's existing rule.
  Links: area theming · summary each high-contrast mode has its own pair at 7:1 and Custom borrows dark
- **D9. An authored-stylesheet theme borrows the default theme's pair (Mark, 2026-12-14).** Asked
  what pair a theme that is an authored stylesheet gets, and offered reading the two properties from
  the authored rules or no pair, Mark chose "Borrow the default theme's pair". Reading the
  properties from the sheet can be added later without undoing this.
  Links: area theming · summary an authored-stylesheet theme takes the default theme's paper and ink
- **D10. Reader takes the Tabard pair (Mark, 2026-12-14).** Asked what Reader, Gopher and Gemini
  pages do with their warm colours, and offered leaving them or Tabard's copy reading the new pair
  while Inker's stays, Mark chose "Reader takes the Tabard pair". Reader follows the theme and mode
  through `SmolwebTheme::App`. Gopher and Gemini keep their per-site colours.
  Links: area theming · draws on turnstone:graphshell-synthesis D50 · summary Reader pages are drawn on the theme's paper and ink
- **D11. Web links keep Genet's colours (Mark, 2026-12-14).** Asked what link colours unstyled web
  pages get, and offered the theme's link colour, Mark chose "Leave Genet's blue and purple". Reader
  and web links therefore differ (D13).
  Links: area theming · summary unstyled web pages keep Genet's link, visited and active colours
- **D12. Paper and ink are the theme's surface and text (Mark, 2026-12-14).** Asked which colours
  the pair is, and offered its own step from the neutral seed, Mark chose "The theme's surface and
  text". There is no new derivation. A page and the panels around it share a ground.
  Links: area theming · amends paper-fallback D3 · summary paper is palette.surface and ink is palette.text in every mode
- **D13. Reader's link, quote and code-block colours are the theme's syntax colours (Mark,
  2026-12-14).** Asked where those three come from, where two hosts already map a theme onto Reader
  and disagree (F6), and offered Pelt's desktop mapping or the warm constants, Mark chose "The
  theme's syntax colours". Link is `syntax.link`, quote is `syntax.quote`, the code-block ground is
  `palette.surface_2`, as the Workshop's reader preview has them.
  Links: area theming · draws on paper-fallback D10 · summary Reader's link and quote are the theme's contrast-gated syntax colours
- **D14. Reader gets its own row (Mark, 2026-12-14).** Asked whether a setting governs Reader's
  colours, and offered D7's row governing both or no setting, Mark chose "Reader gets its own row".
  Two values: theme colours, or the warm ones Reader has today.
  Links: area theming · draws on paper-fallback D7 · summary Reader's colours have their own Appearance row, theme or warm
- **D15. Tabard publishes paper and ink as CSS and DTCG tokens too (Mark, 2026-12-14).** Asked
  whether Tabard still publishes the tokens once D12 made them two existing roles, and offered a
  Rust accessor only, Mark chose "Also CSS and DTCG tokens". Today they repeat surface and text.
  They are names an authored stylesheet can set later, and the pair can part from surface and text
  without a rename.
  Links: area theming · amends paper-fallback D2 · summary Tabard writes paper and ink as CSS properties and DTCG tokens beside the Rust accessor
- **D16. Two plans: one in Genet, one in Cambium (Mark, 2026-12-14).** Asked how the work is split,
  and offered one plan in Cambium or three plans, Mark chose "Genet plan plus a Cambium plan". The
  Genet plan names no Tabard type and can land and be tested alone.
  Links: area theming · amends paper-fallback D1 · summary Genet's page-defaults plan lands first and this plan depends on it

- **D17. Pin active red (Mark, 2026-12-15).** Asked whether to change the colour, block or
  except it, Mark chose "Keep D11 and record active red as an explicit exception. Test the other
  two at 4.5:1 and pin the active colour." Outcome: *applies* D11; refines the test.
  Links: area theming · draws on paper-fallback D11 · summary pin active text and check link and visited contrast
- **D18. Persist in Pandect (Mark, 2026-12-15).** Asked whether to add a sidecar or include Mere,
  Mark chose "Include Mere for the two typed fields, defaults and persistence tests. Keep the UI
  and palette logic in Turnstone." Outcome: *refines*.
  Links: area theming · draws on paper-fallback D14 · summary Pandect stores both preferences
- **D19. Standalone text follows pages (Mark, 2026-12-15).** Asked whether text uses the page
  switch, Reader choice or neither, Mark chose "Use the page toggle for standalone plain text
  through Nematic, with white/black when off. Preserve protocol-specific Gopher and Gemini colours."
  Outcome: *refines*.
  Links: area theming · draws on paper-fallback D7 · summary standalone plain text follows page colours through Nematic
- **D20. Preview matches Reader (Mark, 2026-12-15).** Rather than keep Reader a seed specimen:
  "Match Turnstone in the Reader preview, including default-theme fallback for authored sheets.
  Leave other seed specimens alone." Outcome: *applies*.
  Links: area theming · draws on paper-fallback D9 · summary Reader preview honours authored fallback
- **D21. Shared frame contract (Mark, 2026-12-15).** Initially opted for the parent query and
  asked "why don't we want a contract?" Native, scripted and WPT compositors all consume slots.
  "Fix mismatches in every host and revise the byte-for-byte compatibility promise for those
  frames." On seeing all three paths: "Let that session own Genet including the shared slot
  contract. Implement Cambium, Mere, Inker and Turnstone here against its published API."
  Outcome: *applies* Genet D5.
  Links: area theming · draws on genet:page-defaults D5 · summary Genet owns universal frame correction through the paint slot

### Readings Mark has not ruled

Choices this plan makes so that it can be executed. Build them as written.

1. **Defaults.** D7's row starts on. D14's row starts on theme colours. D50 and D10 ask for both.
2. **Wording.** "Theme colours on pages without their own" (toggle) and "Reader colours" with
   "Theme" and "Warm" (choice). Setting ids `appearance.page_colors` and `appearance.reader_colors`.
3. **One mapping, in Tabard.** `ModePalette` gains the Reader palette as a function, and the
   Workshop's reader preview calls it, so the Workshop shows what Turnstone draws.
4. **Reader's theme changes through a session setter** in Inker, for D5's reason: one code path, and
   a mode or theme change reloads nothing.
5. **Pelt's desktop viewer keeps its own mapping** (F6). It is behind a preview feature.
6. **Link failures** return to Mark, subject to D17's active-red exception.

## Findings

Read on 2026-12-14. `C` is this repository at `cde6b3be`. `T` is Turnstone `main` at `98a4fd0e`.
`I` is Inker at `d2f5c94`. Graphshell (Tinct) at `dd9bfc05`. Re-read each line before editing.

- **F1. Tabard's palette is Tinct's sixteen roles.** `Palette` is in Graphshell's
  `crates/tinct/src/lib.rs` (`bg, surface, surface_2, surface_hover, text_header, text, text_dim,
  text_disabled, primary, on_primary, secondary, on_secondary, tertiary, on_tertiary, success,
  danger`). A `ModePalette` (`C/crates/system/tabard/src/artifact.rs:28-38`) is
  `{ mode, effective_seeds, palette, syntax, typography, categories, measures }`.
- **F2. The host entry point.** `tabard::presentation_palette(presentation, mode, fallback_theme_id)`
  (`tabard/src/appearance.rs:171`). A derived presentation returns its own palette. An authored
  stylesheet presentation has none and borrows the built-in fallback theme in the same mode, and a
  `Custom` mode borrows `Dark`. So D8's Custom rule and D9 already hold for anything read from a
  `ModePalette`.
- **F3. Modes and themes.** `Mode` is `Light, Dark, HcLight, HcDark, Custom(String)`
  (`tabard/src/theme/registry.rs:156-162`; `dark()` at 167). Six built-in themes
  (`registry.rs:72-79`): `theme:default`, `theme:light`, `theme:dark`, `theme:high_contrast`,
  `theme:merely`, `theme:graphshell_night`.
- **F4. CSS and DTCG output.** `tabard/src/css.rs:9` `custom_properties` writes
  `--tabard-color-<role>` for the roles `color_roles` returns (`css.rs:40`, type `[ColorRole; 16]`),
  then gated roles and `--tabard-syntax-*`. `DtcgColorGroup` (`tabard/src/lib.rs:382`) has sixteen
  named fields, `gated` and `syntax`, built in `dtcg.rs` (64 lines). `lib.rs` is 556 lines.
  `ALL_PALETTE_ROLES` (`lib.rs:353`) feeds the Lagrange export, which does not change.
- **F5. Tests that count roles.** `tabard/tests/theme.rs:75`
  `token_and_css_output_are_deterministic_and_map_every_base_role`, `:123`
  `livery_resolves_the_emitted_custom_properties`; `tests/mode_artifacts.rs:30` and `:60` hold arrays
  of exactly 16.
- **F6. Two hosts already hand Reader a theme palette, differently.** The Workshop's reader preview
  (`C/ports/tabard/workshop/src/reader.rs:110-120`, `palette_for_state`): `bg = syntax.surface`,
  `fg = syntax.emphasis`, `link = syntax.link`, `quote = syntax.quote`,
  `pre_bg = palette.surface_2`, swapped live with `set_palette` (124). Pelt's desktop viewer, behind
  `tabard-reader-preview` (`C/ports/pelt/desktop/workspace_viewer.rs:1004-1014`): `palette.bg`,
  `palette.text`, `palette.primary`, `palette.text_dim`, `palette.surface_2`.
- **F7. The syntax colours are gated against `surface`.** `ModePalette.syntax` is
  `tinct::derive_syntax_palette_with` (`artifact.rs:142`). In Tinct's `syntax.rs` (from line 195)
  `surface` is `palette.surface`, every role is held to 4.5:1 against it, 7:1 in high contrast, and
  `emphasis` is `palette.text` passed through that floor. So `syntax.surface` is the paper, and
  `syntax.emphasis` is the ink wherever `palette.text` already meets the floor.
- **F8. Reader's theme is fixed at registration.** `C/ports/pelt/core/src/native.rs`, in
  `sessions_with_host_layer` (from line 149), registers
  `ReaderSessionEngine::new(SmolwebTheme::System)`. The engine and session are Inker's:
  `I/crates/system/document-lanes/src/reader.rs:247` (engine), `:304` (session),
  `reader/session.rs:75` `set_color_mode`. `SmolwebDocument::set_color_mode`
  (`smolweb/appearance.rs:23-40`) re-derives colours from the retained theme with
  `theme_colors(theme, address, mode)`. There is no setter for the theme. `SmolwebTheme::App(palette)`
  (`smolweb/palette.rs:40-44`) is passed through unchanged and ignores the mode (`for_mode`,
  `palette.rs:72-85`). The warm constants are at `palette.rs:79-88`; Tabard holds a copy of the
  module (`C/crates/system/tabard/src/smolweb.rs`, `pub mod smolweb` at `lib.rs:26`).
- **F9. Turnstone hands light or dark to Reader and smolweb sessions, not Livery ones.**
  `T/src/shell/shell_publish_engine_inventory.rs:428-438` computes the colour mode into
  `HostPlacement.color_mode` (`T/src/shell/content_pool.rs:37`, default `LIGHT` at 66).
  `content_pool.rs:269-301` compares and calls `set_color_mode` on the Reader and smolweb sessions.
  There is no branch for a Livery session. `content_pool.rs` is 406 lines and
  `shell_publish_engine_inventory.rs` 551.
- **F10. Turnstone already derives the Tabard palette for its chrome.** `T/src/frame_style.rs:45`,
  `T/src/app/app_shell_chrome_config.rs:453` and `T/src/map_theme.rs:33` call
  `tabard::presentation_palette`. `AppearanceConfig` is at `T/src/shell_services.rs:100-118`, and the
  mode is `appearance.tabard_mode()` (`T/src/shell_services/appearance_config_tabard_mode.rs`).
- **F11. Settings rows.** `T/src/settings_provider.rs`, `describe` (from 374): the toggle to copy is
  `chrome.shellbar.visible` (398 to 407) and the choice is `chrome.shellbar.edge`, built by
  `application_choice_spec` (322). `apply` is at 433. Counts of rows are pinned in
  `T/src/settings_pane/tests.rs` and `T/src/settings_provider/tests.rs`.
- **F12. Turnstone's unmerged synthesis branch** (`synthesis-merge`, not on origin) also edits
  `content_pool.rs`, the settings tests and the Appearance rows. Land Phase 4 on `main`; the branch's
  owner merges it.
### Review, 2026-12-15

- **F13. Palette lookup.** `presentation_palette` clones an already derived palette even if passed a
  different mode. Resolve both presentations from the applied theme, pairing HC with HC. Turnstone
  `src/settings_pane.rs:79-116` only retains two for System. Preserve both across catalog-only
  refresh (`settings_pane/live_settings.rs:185`). Workshop `state.rs:553` clears sheets for seed
  specimens, which is wrong for D20. DTCG reads found in Tabard are export round trips.
- **F14. Persistence and revisions.** Mere `crates/system/pandect/src/application_settings_store.rs:63`
  owns the typed file. Turnstone `settings_provider/owner.rs:507,530` and
  `settings_pane/composition.rs:416` must recognize both ids and external changes. Publishing a
  setting must preserve the applied theme, not silently load an edited draft.
- **F15. Placement.** Both `shell/render/shell_render.rs:161` and `shell/lens/shell_render_lens.rs:75`
  pump documents. `shell_publish_engine_inventory.rs:504` syncs placements before pumping.
  Pelt `pool.rs:143` invalidates retained paint on mutable access; `lib.rs:610` retires the frame
  on mutable session access. Compare before borrowing. **Result:** zero presented frames pass
  before host colours arrive. Turnstone synchronizes after choosing the per-surface appearance
  but before `set_placements`. Pelt's `sync_visibility` can then prepare focused input by
  drawing. The Livery test observes generation zero at spawn and one at admission, still one
  when the first returned scene shows the selected dark paper.
- **F16. Routing.** Inker `crates/inker/inker/src/presentation/builtin.rs:53` routes text/plain
  to nematic.text. Turnstone `src/shell/smolweb_session_engine_ids.rs` omits it. Inker
  `smolweb.rs:299` lowers MIME before scheme, so exclude protocol-specific documents explicitly.
  The headed baseline exposed a second gap: a file URL without a response type selected
  unregistered `nematic.file`, even though the scenario reported content ready. Supply the
  missing MIME for local .txt, .htm and .html at route and spawn, keeping explicit types and
  viewer overrides. Check rendered content and spawn diagnostics as well as scenario exit.
- **F17. Contrast.** All built-in papers pass the ink, Reader link and quote floors; emphasis equals
  ink. Light ActiveText fails even on pure white. D17 preserves Genet's palette. This is a test of
  system tokens, not a claim that every anchor has a UA colour rule.

## Contract

Names and signatures are illustrative, not compile-ready.

| Layer | Where | New item |
|---|---|---|
| Tabard value | `C/crates/system/tabard/src/paper.rs` (new) | `pub struct PaperInk { pub paper: Srgb, pub ink: Srgb }` |
| Tabard accessors | the same file, on `ModePalette` | `paper_ink() -> PaperInk` (`palette.surface`, `palette.text`); `reader_palette() -> smolweb::SmolwebPalette` (paper, ink, `syntax.link`, `syntax.quote`, `palette.surface_2`) |
| Tabard CSS | `css.rs` | `--tabard-color-paper`, `--tabard-color-ink` |
| Tabard DTCG | `DtcgColorGroup`, `dtcg.rs` | tokens `paper`, `ink` |
| Inker | `I/crates/system/document-lanes/src/smolweb/appearance.rs`, `reader/session.rs` | `SmolwebDocument::set_theme(SmolwebTheme) -> bool`, `theme()`; the same pair on `ReaderDocumentSession` |
| Turnstone settings | `AppearanceConfig`, `ApplicationSettings` | `page_colors: bool` (default `true`), `reader_colors: ReaderColors { Theme, Warm }` (default `Theme`) |
| Turnstone placement | `HostPlacement` | what a Livery session should hold (preferred scheme, page defaults or none) and what a Reader session should hold (a theme) |

## Order

1. Genet owns its page-defaults plan and must land before Turnstone integration.
2. Phase 1 (Tabard), Phase 2 (Inker) and Phase 2b (Pandect) are independent of Genet and each other.
3. Phase 3 (Workshop) follows Phase 1.
4. Phase 4 (Turnstone) follows all of them. Turnstone names its family dependencies by
   `branch = "main"`, so they must be pushed first, and Turnstone's lock is repinned before the
   wiring is built.

## Phases

Rules for every phase. One cargo command at a time. Every touched Rust file ends at or under 600
lines by moving code into new files, never by adding an exception. Do not run `cargo fmt` on
existing files. No AI attribution in any file or commit. A main checkout may hold another session's
uncommitted work: stage only the files a phase names, never `git add -A`. Run evidence goes to
`design_docs/archive_docs/receipts/2026-12-10_paper_fallback_plan_receipts.md` in this repository,
and a dated line goes to Progress when a phase lands.

### Phase 1: Tabard names the pair (D2, D3, D8, D9, D12, D15)

1. Add `PaperInk`, `ModePalette::paper_ink()` and `ModePalette::reader_palette()` in a new
   `paper.rs`. `lib.rs` has 44 lines of room; put nothing there but the `mod` line and re-exports.
2. Publish the tokens. `css.rs` writes `--tabard-color-paper` and `--tabard-color-ink` with the
   colour roles, and `DtcgColorGroup` gains `paper` and `ink`. Find who deserializes a
   `DtcgColorGroup`. If anything reads a stored document, give the two fields `#[serde(default)]`
   as `gated` has; if nothing does, add them plainly.
3. The Lagrange export and `ALL_PALETTE_ROLES` stay as they are.
4. One bullet in the Tabard README's list of what the crate publishes.

Tests, in `C/crates/system/tabard/tests/`, one behaviour each, named as sentences:
- Extend the test at `theme.rs:75` so the CSS carries `paper` and `ink`, and the arrays at
  `mode_artifacts.rs:30` and `:60` so they cover the two tokens.
- For each of the six built-in themes and each of `Light`, `Dark`, `HcLight`, `HcDark`: ink on
  paper meets 4.5:1, and 7:1 in the two high-contrast modes; paper is lighter than ink in a light
  mode and darker in a dark one.
- For the same twenty-four: `reader_palette()`'s link and quote meet the same floor on its paper,
  and `syntax.emphasis` equals `palette.text` (F7).
- `presentation_palette` for an authored-stylesheet presentation returns the default theme's pair
  (D9), and for a `Custom` mode the dark pair (D8).
- Extend `livery_resolves_the_emitted_custom_properties` (`theme.rs:123`) so Livery resolves
  `var(--tabard-color-paper)`.

Commands, from this repository's root: `cargo test -p tabard`, then `cargo check -p tabard-workshop`.

Done when: those pass and no other Tabard test changed meaning.

Stop and return to Mark if: any of the twenty-four fails a contrast floor, or `syntax.emphasis`
differs from `palette.text` in any of them. Report the theme, the mode and the two colours. Do not
change a seed or a floor.

### Phase 2: Inker lets a host change a document's theme (D10, reading 4)

1. `SmolwebDocument::set_theme(theme) -> bool` beside `set_color_mode` (F8): store the theme,
   re-derive colours and background with `theme_colors` under the current colour mode, invalidate
   layout only when something changed. A document built from an explicit style sheet (no theme)
   returns `false` and keeps its colours. `theme()` returns the retained theme.
2. `ReaderDocumentSession::set_theme` and `theme()` forward to it. `new_appearance` already copies
   the theme.
3. `ReaderSessionEngine::new(SmolwebTheme::System)` in Pelt stays (F8). No change in this
   repository for this phase.

Tests, beside the existing colour-mode tests in `document-lanes`:
- Setting `App(palette)` on a `System` document changes its text and background colours, and its
  link colour, to the palette's. Setting it again returns `false`.
- With an `App` theme, `set_color_mode` changes nothing (F8). Setting `System` again restores the
  warm colours for the current mode.
- Scroll position, folds and focus survive a theme change.

Commands, from Inker's root: `cargo test -p mere-lanes --features smolweb -- theme` (the package is `mere-lanes`, the
library `mere_document_lanes`).

Done when: those pass and the change is on Inker `main`.

### Phase 2b: Pandect stores both choices (D18)

In Mere's `pandect`, add the typed fields from Contract to `ApplicationSettings` and its default.
Test legacy files including flattened themes, and save/reload non-default values. Done when
`cargo test -p pandect -- application_settings_store` passes and the public types are on main.

### Phase 3: the Workshop preview uses Tabard's mapping (D20)

`palette_for_state` (F6) calls `reader_palette()` on the derived appearance and converts the five
strings to Inker's `SmolwebPalette`. For an authored sheet use the default theme instead (D20).
Test this with a distinct draft and leave all non-Reader seed previews alone.

Test: the Workshop's existing reader tests pass unedited. Add one: `palette_for_state` equals the
converted `reader_palette()` for the default theme in light and dark.

Command: `cargo test -p tabard-workshop`.

Done when: that passes. Pelt's desktop viewer is not touched (reading 5).

### Phase 4: Turnstone wires both (D5, D7, D10, D11, D14)

Repin first: Genet, Cambium, Mere and Inker at the commits that hold the work above. Then, on Turnstone
`main`:

1. **Settings.** Project the Pandect fields through `ChromeSettings` and `AppearanceConfig` (F14).
   Test revisioned writes, reload and both settings changing independently. Add the two rows after the theme rows,
   copying the toggle and the choice in F11, and their `apply` arms. Update the row counts in the two
   test files (F11).
2. **The pair.** Where the colour mode is computed (F9), also compute the live `ModePalette` with
   `tabard::presentation_palette` as `frame_style.rs:45` does, and from it `paper_ink()` for both
   schemes of the current theme and `reader_palette()` for the current mode. Converting Tabard's
   `Srgb` to Genet's colour type and to Inker's palette strings happens here and nowhere else.
3. **Placement.** `HostPlacement` carries, beside `color_mode`: for Livery sessions, the preferred
   scheme (`mode.dark()`) and the page defaults, or none when `page_colors` is off; for Reader
   sessions, `SmolwebTheme::App(reader palette)` or `SmolwebTheme::System` when `reader_colors` is
   `Warm`.
4. **The stale check** (`content_pool.rs:269-301`). Add a branch for a Livery session: set the
   normal scheme to `Light` once, and the preferred scheme and page defaults whenever they differ
   from the host's. Extend the Reader branch: set the theme when it differs. Gopher and Gemini
   sessions keep their branch unchanged. If `content_pool.rs` would pass 600 lines, move the
   per-engine sync into a new sibling file first.
5. **Plain text (D19).** Register Nematic text. Test standalone file and HTTP text, both toggle
   states, and protocol text retaining its site theme. Do not route plain text through HTML.
6. **The first frame (D5).** A just-spawned Livery or Reader session must hold the host's values
   before its first drawn frame. Find how many frames can pass between spawn and the first run of
   the stale check, and record it in Findings.

Tests, beside `content_pool`'s existing tests:
- A placed Livery tile gets the pair and the preferred scheme. Changing the mode changes both.
  Changing the theme changes the pair. Turning `page_colors` off sets page defaults to none and
  leaves the preferred scheme following the mode.
- A placed Reader tile gets `App` with the theme's five colours; `Warm` gives it `System`; a mode
  change under `Theme` gives it a new palette.
- A placed Gemini tile gets neither call.
- Settings: both rows appear, apply, persist and reload; a settings file written before this change
  loads with both defaults.
- D11's check: for each built-in theme, in light and dark, Genet's default `LinkText`,
  and `VisitedText` meet 4.5:1. Pin `ActiveText` to #ff0000 in light and #ff7070 in dark (D17).

Commands, from Turnstone's root, with the environment the repository's own rules give:
`cargo check --lib --tests`, `cargo test --lib -- content_pool`, `cargo test --lib -- settings`.

Headed check, once, with `TURNSTONE_ROOT` set to a fresh folder so the real profile is untouched:
open a bare `.html` file, a plain text file, a page that styles its body, a page with
`color-scheme: light dark`, a Gemini page and a Reader page, in light, then dark, then with each row
switched. Compare with the table in the Genet plan's Contract. Watch the first frame of each.

Done when: the tests pass; the headed check matches the table and no first frame shows white before
the paper in a dark mode; every touched file is at or under 600 lines; the change is on Turnstone
`main`.

Stop and return to Mark if: a first frame flashes Genet's default (D5 says the engine option then
comes back to him); or the D11 test fails for any theme (reading 6).

### Phase 5: closeout

Update this plan's Status and Progress, this repository's `DOC_README.md` line, and Turnstone's
synthesis plan where its Phase P5 still lists the paper fallback. Clean up nothing that this plan
did not create.

## What must not change

- **Gopher and Gemini per-site colours** (`site()` and `SmolwebTheme::Site` in Inker, and
  Turnstone's `SmolwebTheme::default()` registration). Phase 4 tests that those sessions get no call.
- **The warm constants** stay in both copies. With D14 they are still what Reader's `Warm` shows and
  what other hosts get from `System`.
- **Tinct.** No change and no release (D2).
- **Stored files.** Theme libraries hold seeds, and the pair is derived on load. The settings file
  gains two keys with defaults. DTCG output gains two tokens.
- **Pelt.** `pelt-core` gains no parameter and names no Tabard type.
- **Pages that style themselves, form controls and link colours.** See the Genet plan.

## Not in this plan

- The page engine's half (the Genet plan).
- Giving Gopher and Gemini pages the pair (ruled out by D50).
- Reading `--tabard-color-paper` from an authored stylesheet (D9 leaves it for later).
- Bringing Pelt's desktop reader preview into line (reading 5).
- `prefers-contrast` for web pages in the high-contrast modes.

## Progress

- 2026-12-10: first draft written from reading code, with eleven open forks.
- 2026-12-14: the toolkit moved from Graphshell to this repository. Mark answered sixteen forks.
  Plan rewritten against the code at the commits in Findings and split in two (D16). No code
  touched.
- 2026-12-15: verified ownership, live setting and presentation paths, contrast and routing.
  Recorded D17 to D21. The companion Genet plan covers all three frame consumers.
- 2026-12-15: Phase 1 implemented. Paper and ink are Tabard roles in Rust, CSS and DTCG.
- 2026-12-15: Phase 2 implemented in Inker `4682279`. The retained theme is mutable; explicit
  styles stay intact. Phase 2b implemented in Mere `1e3b75c68`. Pandect omits default values
  so a legacy settings file can round-trip byte for byte.
- 2026-12-15: Phase 3 implemented. Reader preview uses the shared mapping and D20 fallback.
  Workshop's accessibility test now compares transformed window bounds with painted boxes.
- 2026-12-15: Phase 4 landed on Turnstone main as `7001a15c` against Genet `4bc64ceef33`.
  The settings and content pool suites passed (137 tests). The first and settled
  application captures matched the expected paper and ink in all 24 headed cases.
  The separate window tear-out timeout is recorded in the test results.
- 2026-12-15: Phase 5 closed the paper work in Turnstone's synthesis P5 and this index.
  Tile identity bars and the other P5 work remain separate.
