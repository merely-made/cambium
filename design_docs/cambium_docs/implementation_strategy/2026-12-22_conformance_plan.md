# Standards conformance: controls, assistive technology, automation and diagnostics

**Status:** 2026-12-22: plan; nothing is built. Three questions are with Mark (Open questions 1 to 3). The phases are written on the recommended answers and say what changes under the others.

**For:** everything in Cambium that a published accessibility or automation standard speaks to: what a control says and does, what assistive technology can do to it, how a script finds and operates it, and how the result is checked. Mark, 2026-12-22: "i authorize a max, ultra opus 5.6 thread to work on standards conformance. implementing ui staples, performance, really anything's good automation, diagnostics, accessibility, all sound reasonable to me. plans on hand?"

Not here:

- Acceptance by a person using a screen reader or input method: A1 in `graphshell/design_docs/graphshell_docs/implementation_strategy/2026-10-28_platform_qualification_plan.md`. Nothing measured under this plan counts as that.
- The zoom dial, bindable commands and the routing ladder: C4 and C6b in `graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-14_command_surfaces_plan.md` (below, "the command surfaces plan"). CF2 builds the leaf event that C6a there asks for.
- HTML form widgets inside pages: UA3 to UA6 in the [presentation plan](2026-10-28_cambium_presentation_plan.md). They read the same semantics CF1 adds.
- Owner-issued target lifetimes in producers: M1 in `graphshell/design_docs/graphshell_docs/implementation_strategy/2026-10-28_diagnostics_and_accessibility_plan.md` (below, "the diagnostics plan").

Receipts go to `archive_docs/receipts/2026-12-22_conformance_plan_receipts.md` (DOC_POLICY §8). Every code block here is illustrative: it shows the shape, and names may change when built.

## What it is measured against

| Source | What it decides here |
| --- | --- |
| [ARIA Authoring Practices](https://www.w3.org/WAI/ARIA/apg/patterns/), 19 pattern pages | Each control's roles, states, keys and focus |
| [WCAG 2.2](https://www.w3.org/TR/WCAG22/) levels A and AA, read for desktop software through [WCAG2ICT](https://www.w3.org/TR/wcag2ict-22/) | Contrast, target size, dragging, hover content, focus, timing, status messages |
| [Section 508](https://www.access-board.gov/ict/) 502.3 and 503.2 | What assistive technology must be able to read, set and trigger; honouring the system's settings |
| AccessKit 0.25.2 and its Windows adapter 0.35.3 | What a property or action becomes on the platform |
| [Playwright's actionability checks](https://playwright.dev/docs/actionability) and role locators | When a scripted click is allowed, and how a control is found |

The tooltip and window splitter patterns are marked as work in progress by their authors. WCAG 2.4.13 (focus appearance) and 2.3.3 (animation from interactions) are level AAA: the checker reports them and does not gate on them.

## Constraints

- Genet owns computed DOM accessibility semantics, hosts own surface mappings, Taproot selects and drives (diagnostics plan, Constraints).
- Routing a request is distinct from finishing the work, and a declined request never claims success (diagnostics plan, M5).
- Machine, native and human acceptance stay separate (diagnostics plan, Constraints). "Never count a direct invocation as a pointer, keyboard, screen-reader or rendering test" (command surfaces plan, D5).
- Readings, intentions and outcomes stay distinct, customization is explicit, and semantic identities are used rather than accessibility hashes (Mark, 2026-12-15, as relayed by the project coordinator).
- In-process `Leaf` stays reserved for host Rust code, inside a clip the host enforces (command surfaces plan, D22).
- A new reusable control enters the [component catalog](../technical_architecture/component-catalog.md) in every state, and its sheet follows [control tokens](../technical_architecture/control-tokens.md): the default look does not move.
- The `mere-surface-api` compatibility crate stays. Commit 77374023 adds published controls and search to surfaces, and an identity to the reading toolbar. Those are inputs here, not work.

## Where Cambium stands

Read from source at 94d3bcb6. None of it has been run yet; CF13 runs it.

| What is asked | Today | Phase |
| --- | --- | --- |
| Assistive technology can run every action it is offered (508 502.3.11) | Click, focus and numeric set arrive. Expand, collapse, text set and scroll into view are dropped in `map_parts`, after the Windows client has been told they succeeded | CF2 |
| It can set values and text (502.3.5, 502.3.9) | Numbers only | CF2, CF3 |
| It can follow and move the insertion point and selection (502.3.12, 502.3.13) | An app text field publishes its value as one string without text runs, so there is nothing to read by character, word or line | CF3 |
| Relationships are published (502.3.6, WCAG 1.3.1) | Genet's model has no field for the popup a combo box controls, the highlighted option, position in a set, modal, invalid, busy or current | CF1 |
| Focus order holds and dialogs contain it (2.4.3) | `modal` writes `aria-modal`. Tab still reaches the window behind, and so does the pointer when outside-click dismissal is off | CF4 |
| Hover content can be dismissed, hovered and kept (1.4.13) | The preview in `detail_popover` shows on hover only and has no Escape | CF4 |
| Dragging has another way (2.5.7) | `reorderable_list` has none for a pointer | CF5 |
| Targets are 24 by 24 px or spaced (2.5.8) | Two controls are below it: the scope trail button and the document rail's tab close, 20 px at regular density and 18 px at compact | CF7 |
| The system's contrast, colour and text size are honoured (503.2) | Cambium's hosts read none of them. Turnstone follows light and dark itself | CF7 |

The first row matters most on Windows. AccessKit withholds the Invoke pattern from anything with an expanded state or a popup, and offers ExpandCollapse instead. ExpandCollapse is what gets dropped, so a client working through those patterns cannot open a disclosure, `select`, menu button or tree branch.

## Phases

### CF1. Semantics the platform can hear

**Where:** Genet `components/shared/document-session-api/src/a11y.rs` and its two lowerings, `components/genet-render/src/a11y.rs` and `ports/ortet/src/a11y.rs`; Rootstock `semantics.rs`, `semantics/retained.rs` and `document_projection.rs`; the web host's `mirror.rs`.

Illustrative:

```rust
pub struct DocumentA11yRelations {
    pub controls: Vec<DocumentA11yNodeId>,
    pub labelled_by: Vec<DocumentA11yNodeId>,
    pub described_by: Vec<DocumentA11yNodeId>,
    pub details: Vec<DocumentA11yNodeId>,
    pub active_descendant: Option<DocumentA11yNodeId>,
    pub error_message: Option<DocumentA11yNodeId>,
}

pub struct DocumentA11ySet {
    pub level: Option<u32>,
    pub position: Option<u32>,
    pub size: Option<DocumentA11yCount>,
}
```

`DocumentA11yNode` gains `relations`, `set`, `placeholder`, `role_description`, `key_shortcuts`, `numeric_step` and `numeric_jump`. `DocumentA11yState` gains `modal`, `busy`, `multiselectable`, `invalid`, `current` and `autocomplete`. Each is `#[serde(default)]`. Roles that fall to a generic container today get their own: tooltip, alert dialog, search, search box, meter, row group, complementary, banner, scroll bar.

| ARIA | AccessKit | Rule |
| --- | --- | --- |
| `aria-controls`, `aria-activedescendant`, `aria-errormessage`, `aria-details`, `aria-labelledby`, `aria-describedby` | `set_controls`, `set_active_descendant`, `set_error_message`, `set_details`, `set_labelled_by`, `set_described_by` | An id that names no node in the published tree is dropped and reported. AccessKit's consumer unwraps the lookup for `controls`, so a dangling one would panic |
| `aria-posinset` | `set_position_in_set(n - 1)` | One-based in ARIA, zero-based in AccessKit |
| `aria-setsize` | `set_size_of_set` on the container | The Windows adapter reads it from the nearest ancestor and ignores it on the item |
| `aria-level` | `set_level(n - 1)` | Headings do this already; tree items, rows and list items join |
| `aria-modal`, `aria-busy`, `aria-invalid`, `aria-current`, `aria-multiselectable`, `aria-autocomplete` | the setter of the same name (`set_aria_current`, `set_auto_complete`) | |
| `aria-placeholder`, `aria-roledescription`, `aria-keyshortcuts` | `set_placeholder`, `set_role_description`, `set_keyboard_shortcut` | |
| Step and page step of a range | `set_numeric_value_step`, `set_numeric_value_jump` | Windows SmallChange and LargeChange |

- Position and size are counted from the DOM when they are not authored, over items of the same role in the nearest container. A set whose authored size is unknown is not counted.
- A `select` publishes its current value. `aria-label` alone leaves a reader with the label and no value.
- Option and tree item advertise Click by role. Rows, cells and column headers advertise it when they can be activated.
- Rootstock's full and retained paths give the same tree. Retained nodes are lowered again without passing through `compose_from`, so whatever Rootstock adds is added on both.

**Done when:** each row of the table has a test through both lowerings, the retained path and the web mirror; random attribute edits give equal trees from the full and retained paths; removing a popup drops the reference in the same publication; and an open `select` reads out its value, expanded state, list, highlighted option and "3 of 12" from the published tree.

**Needs:** Open question 1. Under its answer C, Rootstock writes the same facts from DOM attributes on both of its paths, and web pages keep today's semantics.

### CF2. Actions from assistive technology, and leaf events

**Where:** Rootstock `lib.rs`, `a11y_request.rs`, `frame/accessibility.rs`; the native adapter `cambium-winit-a11y/src/lib.rs`; the web host's `events.rs`; `cambium/src/runner/`; `sprigging/src/lib.rs`.

Illustrative:

```rust
pub enum A11yAction {
    Click, Focus, Increment, Decrement, Expand, Collapse,
    SetValue(f64), SetText(String), ReplaceSelectedText(String),
    SetTextSelection { anchor: usize, focus: usize },
    ScrollIntoView, ShowContextMenu,
}

pub enum A11yDispatch {
    Handled, Unchanged, Unhandled,
    Rejected(A11yRejection), ProducerDeclined,
}
```

| Request | Goes to | If nothing there takes it |
| --- | --- | --- |
| Click | the click handler | `Unhandled` |
| Focus | focus, when the node can hold it | `Rejected(Unsupported)` |
| Increment, Decrement | a step handler | the value handler with the value moved one step and clamped |
| Expand, Collapse | an expand handler that takes the wanted state | click, only when the state differs; an equal state is `Unchanged` |
| SetValue | the value handler | `Unhandled` |
| SetText, ReplaceSelectedText, SetTextSelection | the field's own edit path, so undo, change events, read-only and length rules hold | `Unhandled` |
| ScrollIntoView | Rootstock's scroll request | `Unchanged` when already in view |
| ShowContextMenu | the handler behind the secondary press and the menu key | `Unhandled` |

- An action is advertised only when this table gives it somewhere to go.
- The runner's `dispatch_*` calls return the app's actions and do not say whether a handler ran. They gain that answer; `Handled` rests on it.
- A click from assistive technology carries no pointer position. Today it says (0, 0). A handler that needs a place uses the centre of the node.
- Text offsets are byte offsets on grapheme boundaries. The adapter converts AccessKit's run and character index.
- Rootstock owns this routing. That answers the diagnostics plan's open question "Who routes the wider action set now?", and its text changes when this lands.

The leaf event follows C6a: "a routed event for a live occurrence and generation: interaction ID, phase, local hit or semantic action, and cancellation reason as applicable".

```rust
pub struct LeafEvent {
    pub occurrence: LeafLifetime,
    pub interaction: InteractionId,
    pub phase: LeafPhase,     // Begin, Update, Commit, Cancel(CancelReason)
    pub input: LeafInput,     // Pointer, Wheel, Key, Semantic(A11yAction)
}

pub struct LeafResponse {
    pub action: Option<LeafAction>,   // a step or a typed intention
    pub redraw: bool,
    pub capture: Option<CaptureRequest>,
}
```

A leaf's paint sits inside an outer clip, and a splice whose `PushClip` and `PopClip` do not balance is refused with the leaf named (D22).

**Done when:** every row runs through the native queue and the web mirror and asserts that one handler ran and what was reported; a disabled, hidden or inert target is refused before any handler; a leaf gets begin, update and commit, exactly one cancel when capture is lost and nothing after it; a replaced leaf gets none of the old gesture; an unbalanced splice is refused.

### CF3. Text fields that can be read and edited from outside

**Where:** Rootstock `document_projection.rs` and `owned_layout/text_geometry.rs`; `cambium/src/{text,editor,styled_field,block_editor}.rs`.

- A field gets one text run child per painted line, split where style or direction changes. Runs carry `character_lengths`, `character_positions`, `character_widths`, `word_starts` and the links along a line. The field carries `text_selection`. Positions come from the layout that was painted.
- The value and runs hold committed text. A composition in progress is not part of them.
- Fields accept a label, placeholder, required, read-only, disabled, and an error with its text. The error is linked only while the field is invalid.
- A password field publishes one mask character per grapheme. Its text never enters the accessibility tree, web mirror, scenario captures or history.

**Done when:** reading by character, word and line gives the right strings and rectangles over emoji, combining marks, Chinese, right-to-left text and a wrapped line; a selection set from outside moves the caret; replacing the selection makes one undo step; a read-only field refuses; and a search of all four outputs for a typed password finds nothing.

**Needs:** CF2.

### CF4. Focus scopes, modality and hover content

**Where:** `cambium/src/runner/`, `overlay_surface.rs`, `popover.rs`, `detail_popover.rs`, `scope_navigation.rs`; Rootstock hit testing and semantics.

```rust
pub struct FocusScope {
    pub contain: bool,
    pub restore: bool,
    pub initial: InitialFocus,   // First, Requested, Container
}
```

- The runner holds a stack of containing scopes. The top one bounds Tab, spatial navigation and programmatic focus. Everything outside it is inert to pointer, keyboard, assistive technology and scripts, and leaves the accessibility tree.
- Opening records what had focus. Closing returns there, or to the opener's nearest surviving focusable ancestor.
- Escape closes the topmost thing only.
- Dialogs, popovers and command surfaces use this one mechanism. A `select` list does not contain focus.
- Hover content has one contract: it shows on focus or after a hover delay, stays while the pointer is over the trigger or the content, hides on Escape without moving focus, and is linked by `aria-describedby`. The delays are settings.

**Done when:** Tab and Shift+Tab wrap inside a modal dialog; a click, key, assistive request and script step aimed behind it are each refused and reported; closing nested dialogs returns focus step by step, also when the opener has gone; and hover content passes each clause of 1.4.13 from the pointer and the keyboard.

### CF5. Existing controls, brought to their pattern

Three shared pieces, so each rule is written and tested once:

- `ListNavigation { len, page, wrap, axis, reversed }` turns a key into the next index and skips disabled items. `select`, lists, menus, tabs, toolbars, trees and grids use it.
- `TypeAhead { buffer, last, reset_after }` finds the next item starting with the typed characters. Repeating one character cycles.
- `IdScope` gives a control's parts ids that are unique per instance and held in view state, so two copies on a page never share an `aria-controls` target.

| Control | What changes |
| --- | --- |
| `select` | Arrows move a highlight; Enter, Space, Tab, Alt+Up or leaving commits; Escape restores. Page Up and Page Down move ten; type-ahead; disabled options; ids on the list and options; closes on an outside press |
| `menu()` | Removed. It has no roles or keys, `command_menu` covers it, and a search of Graphshell, Turnstone, Woodshed, Knot, Isocosm and Cleromancy found no caller |
| `command_menu`, `command_menu_bar` | Type-ahead; submenus of any depth; check and radio items; separators; focus returns to the opener |
| `command_palette` | A real text field with input method, paste and selection support, built on the combo box in CF6 |
| `slider` | A range with step and page step, value text, vertical orientation, disabled |
| `range_scrubber` | Pins become controls beside the slider; a cancelled drag restores the earlier value |
| `tabs` | The close button leaves the tab element; Delete closes; tab and panel name each other; activation on focus or on Enter is a setting |
| `reorderable_list`, `split`, `resize_handle` | A single-pointer way to move without dragging; splitters take Enter to collapse and restore, Home and End, and publish value and controlled pane |
| `checkbox`, `toggle`, `button` | A label is required in place of the fixed "Checkbox" and "Toggle"; mixed state; disabled; pressed |
| `grid`, projection table | Selection on rows and cells; Page Up, Page Down, Ctrl+Home, Ctrl+End; Enter goes into a cell's control and Escape comes out |
| Tree and disclosure | Type-ahead, `*` to open siblings, level and position |
| Links | Enter only; an element without a role stops taking Space |

Callers that build a struct literal or depend on `select` committing per arrow key need a change. Users of `select` outside this repository: Turnstone (`ports/graphshell/src/web_tree/`), Cleromancy (`src/ui/view/`), Woodshed (`woodshed-views`, `ringdown-views`, `hocket-genet`) and Knot (`apps/desktop/src/composition/recipe/`).

**Done when:** each row has a table-driven test of keys and attributes named after its pattern, every state is in the catalog, and CF8 finds nothing in the catalog.

**Needs:** CF1 for what is published, CF4 for menus and popovers, and Open question 1 for callers in other repositories.

### CF6. The missing staples

| Control | Role | Contract |
| --- | --- | --- |
| Number field | `spinbutton` | Value, bounds, step, page step, format. Typed text is kept until commit and marked invalid when it does not parse. Home and End move the caret. The wheel changes it only when focused and allowed |
| Progress bar | `progressbar` | Known progress, or unknown (value omitted). Announced at steps the app sets |
| Meter | `meter` | A value between bounds, with text for its band |
| Toasts | `status`, `alert` | A queue the app owns. Timing pauses on hover and focus and is a setting; a toast holding an action stays until dismissed |
| Dialog, alert dialog | `dialog`, `alertdialog` | On CF4. An alert dialog is described by its message and starts on the least destructive action |
| Tooltip | `tooltip` | CF4's hover contract, reusable |
| Search field | `searchbox` | Clear button; Escape clears |
| Password field | `textbox`, published as a password input | CF3's masking; reveal is a pressed button |
| Combo box | `combobox` with `listbox` | Completion none, list or both; free text or must match; loading and empty are announced |
| List box | `listbox` | One or many, with the recommended selection keys; groups |
| Tree grid | `treegrid` | Rows that open, over the existing grid |
| Toolbar | `toolbar` | One tab stop with arrow keys, either orientation |
| Link | `link` | Enter only |
| Date field and calendar | `spinbutton` parts and a `grid` in a dialog | Typed or picked; week start and format follow the locale |

**Done when:** each is in the catalog in every state with its keys and attributes tested, works by pointer, keyboard, assistive request and script, and CF8 finds nothing.

**Needs:** CF3, CF4 and CF5's shared pieces.

### CF7. System settings, contrast, size and direction

```rust
pub struct SystemPreferences {
    pub motion: Motion,               // Full, Reduced
    pub contrast: Contrast,           // Normal, More, Forced
    pub scheme: Option<Scheme>,       // Light, Dark
    pub text_scale: f32,
}

pub enum PreferenceChoice<T> { System, Fixed(T) }
```

- Each host reads what its platform publishes and reports changes while running. Rootstock resolves it against the app's choice.
- Motion drives Tabard's `motion` measure, which no sheet reads today, and the scrollbar fade. Contrast picks Tabard's high-contrast themes. Text scale multiplies `Typography`.
- Contrast is measured on what was laid out: 4.5 to 1 for text, 3 to 1 for large text, control edges, states and the focus ring.
- A target under 24 px passes on spacing, or its hit box grows and its drawn size stays.
- `ListNavigation::reversed` and logical properties in the sheets carry right-to-left. Genet already lays out `direction: rtl`.

**Done when:** changing each setting on Windows, macOS, Linux and in a browser changes a running catalog, an app override wins, and the catalog passes contrast and target checks in every Tabard theme and density, at 200% text and right-to-left.

**Needs:** Open question 3. Under its answer B, `PreferenceChoice` defaults to the app's value.

### CF8. A conformance checker

`uxtree::conformance`, beside `uxtree::lint`, over the composed tree and layout facts. Turnstone and Graphshell's registry already run `lint`, so they can run this without new plumbing.

| Rule | Source |
| --- | --- |
| Interactive roles have a name, and it contains the visible label | 4.1.2, 2.5.3 |
| A role has the states it requires (a slider its value and bounds, a combo box its expanded state) | ARIA patterns |
| Items sit in their container: option in list box, tab in tab list, row in grid | ARIA patterns |
| Every reference resolves; the highlighted option is inside the controlled popup | ARIA patterns |
| A button, tab, option or menu item contains no other control | ARIA patterns |
| A composite control has one tab stop | ARIA patterns |
| Every advertised action has a route (CF2) | 508 502.3.11 |
| Hidden and inert nodes hold no focus; one modal is on top and focus is inside it | 2.4.3 |
| The focused control is not fully covered | 2.4.11 |
| Contrast and target size (CF7) | 1.4.3, 1.4.11, 2.5.8 |

A finding names the rule, node, authored key, role, name and measured value. A waiver names the rule and node, and carries a reason.

**Done when:** each rule has a tree that passes and one that fails, the catalog test runs the checker over every state, and a Mandrake step runs it on a live window and writes the findings into the report.

### CF9. Finding and operating controls by role and name

**Where:** Genet `components/taproot/`; `mandrake/src/{probe,clicks}.rs`.

```rust
pub struct Locator {
    pub role: Option<String>,
    pub name: Option<NameMatch>,      // Contains (ignores case) or Exact; both trim
    pub key: Option<String>,
    pub states: StateFilter,          // checked, disabled, expanded, level, pressed, selected
    pub within: Option<Box<Locator>>,
    pub surface: Option<String>,
    pub nth: Option<usize>,
}
```

- An action needs exactly one match. None or several fails and lists the candidates.
- Before a click the target is visible, in the same place for two frames, enabled, not inert, and the thing the pointer would hit. Typing needs it visible, enabled, editable and not inert. A failure names the check, and what is in the way.
- The key step takes any chord Cambium's key type can hold.
- Calling an action directly stays a separate verb and is labelled that way in the report.
- Existing scenarios keep their selectors and meaning.

**Done when:** the catalog is driven by role and name alone, each check has a scenario that fails on it for the stated reason, and the existing scenarios pass unedited.

**Needs:** Open question 1. Under answer C, the locator lives in Mandrake over the composed tree.

### CF10. Interaction history

A ring in Rootstock, under the command surfaces plan's D5: "Redact before insertion, including free text, composition, URLs, argument values, secrets and private names. Show eviction and dropped events."

```rust
pub struct InteractionRecord {
    pub sequence: u64,
    pub since_start: Duration,
    pub route: Route,                 // Pointer, Keyboard, Composition, Assistive, Script, Direct
    pub step: Step,                   // a kind and counts, never characters
    pub target: Option<TargetRef>,    // surface, role, authored key
    pub outcome: Outcome,             // handled, unhandled, rejected with a reason, cancelled
    pub frame: Option<u64>,
}
```

Record count, field size and age are settings, and zero turns it off. Detailed recording is armed explicitly, shows that it is on, and reopens disarmed. The environment traces `CAMBIUM_HOST_KEY_TRACE` and `CAMBIUM_HOST_PERF_TRACE` read from this ring, so typed text stops reaching stderr.

**Done when:** the same control operated by pointer, keyboard, assistive request and script gives four records that differ in route; eviction is visible; a typed password and a private name are absent from the ring; and a stopped dispatch says where it stopped.

### CF11. Derived ids that do not move

U4 in `graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-06_uxtree_spine_plan.md`. `node_id_for_path` and `graft.rs` use Rust's `DefaultHasher`, whose algorithm is unspecified. Rootstock's `produced_node_id` uses FNV-1a.

**Done when:** `uxtree` exports one named FNV-1a function that both use, a test pins the ids of known paths, and the docs say that a derived id is an address within one tree and is never stored. Scripts and stored records use the authored key, which the native adapter already publishes as AccessKit's `author_id`.

**Needs:** Open question 2. Under its answer B, only the documentation changes.

### CF12. Cheaper action handling and publication

- `admit_a11y_request` projects the whole window for every request. When the published inputs have not changed, it looks the node up in the retained tree.
- `a11y_inputs` returns nothing as soon as the window holds a leaf or producer, so such a window composes its whole tree at every sync. Leaf and producer revisions join the inputs.
- Measured before and after: requests, publication and focus traversal at 5,000 nodes; text runs at 10,000 lines; the checker over the catalog.

**Done when:** a hundred requests against an unchanged window project it at most once; a window with an unchanged leaf skips composition as one without does; and both are asserted by counting projections, with timings in the receipts.

### CF13. Machine acceptance on native and web

- **Windows:** a UI Automation client in its own process opens a disclosure, picks a `select` option, types into a field, steps a slider and closes a dialog in the catalog, reading each result back.
- **macOS and Linux:** the same flows through each platform's accessibility API on a fleet machine.
- **Browser:** a published ARIA checker over the mirror DOM in Chromium, and the same flows by keyboard.
- The baseline of the Windows flows is recorded on 94d3bcb6 first, so "Where Cambium stands" is measured and not only read.

**Done when:** each flow has a run on the platform it names, recorded as a machine run.

## Which phases share files

| Files | Phases |
| --- | --- |
| Rootstock accessibility, both bridges, Sprigging, Genet's model | CF1, CF2, CF3, CF12 |
| `cambium/src` controls, runner focus, sheets, catalog | CF4, CF5, CF6, CF7 |
| `uxtree`, Mandrake, Taproot | CF8, CF9, CF10, CF11 |

Lanes that split along these rows can run side by side. CF2 and CF4 both touch the runner's dispatch files.

## Decisions

None yet. Mark's answers enter here as `conformance D1` onward, in his words.

## Open questions

1. **Which repositories may this change?** Asked 2026-12-22. A (recommended): Genet, plus the call sites these changes break in other repositories. B: Genet only, with broken call sites listed. C: Cambium only.
2. **Is the derived id hash fixed?** (U4.) Asked 2026-12-22. A (recommended): FNV-1a in both places with pinned ids; every id `uxtree` derives changes once. B: unpinned, and documented as never stored.
3. **Do Cambium apps follow the system's settings by default?** Asked 2026-12-22. A (recommended): yes, with an override in each app. B: opt in.
4. **Does a colour picker belong in CF6?** Not asked yet. No published pattern covers it, and settings rows edit colour as text today (`control-tokens.md`, "Setting kinds for tokens").

## Findings

All 2026-12-22, read from source and not run, unless stated.

- `map_parts` (`cambium-winit-a11y/src/lib.rs`) maps Click, Focus and finite numeric SetValue. Every other action returns `None`.
- In `accesskit_windows` 0.35.3, `set_expanded` sends Expand or Collapse, `IValueProvider::SetValue` sends text, `ScrollIntoView` sends ScrollIntoView, and selecting an item sends Click. In `accesskit_consumer` 0.39.3, `is_invocable` is false for anything that supports toggle or expand and collapse.
- Genet's `neutral_actions` (`genet-render/src/a11y.rs`) advertises Click for thirteen roles. Option, tree item, grid cell, row and column header are not among them, so selecting an option through UI Automation is refused as unsupported.
- `apply_a11y_requests` (`cambium-rootstock/src/frame/accessibility.rs`) reports `Dispatched` for a node whether or not a handler took it.
- `trait Leaf::event` is declared and never called; `LeafEvent` and `LeafAction` are empty.
- `select.rs` commits on every arrow key, publishes no value for its combo box role, and gives its options no ids.
- Genet's `genet-livery` has no `prefers-*` or `forced-colors` media query, so settings reach Cambium's sheets through Tabard's measures and themes.
- The WCAG, WCAG2ICT and Section 508 requirements above were taken from a summary of those pages rather than their full text. A threshold is checked against the source before it becomes a gate.

## Progress

- 2026-12-22: plan written. `cargo clippy --workspace --all-targets` on 94d3bcb6 finishes without errors, with existing warnings.
- 2026-12-22: baseline tests on 94d3bcb6, Windows, debug build: 1,287 pass and none fail. By crate: `cambium` 505 and 2 for the component catalog, `cambium-a11y` 66, `cambium-winit` 5, `cambium-desktop` 205, `cambium-rootstock` 303, `mandrake` 55, `meristem` 53, `sprigging` 30, `uxtree` 41, `workbench` 22. Another 26 are marked ignored because they open windows or use the GPU, and were not run.
