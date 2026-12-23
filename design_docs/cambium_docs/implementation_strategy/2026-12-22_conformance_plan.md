# Standards conformance: controls, assistive technology, automation and diagnostics

**Status:** 2026-12-23: CF2 and CF12 are on main, and CF2's actions pass in Chromium and through Windows UI Automation. CF3 is being built. The other phases are not built. Mark answered the first three questions on 2026-12-23 (Decisions), so nothing waits on him.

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

Read from source at 94d3bcb6, before any of this was built. Findings has what was then measured. CF13 measures through the platforms themselves.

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

**Needs:** D1. Another session works in Genet at the same time and touches `genet-render/src/a11y.rs`, so the new parts go into files of their own beside it.

### CF2. Actions from assistive technology, and leaf events

**Where:** Rootstock `lib.rs`, `a11y_request.rs`, `frame/accessibility.rs`; the native adapter `cambium-winit-a11y/src/lib.rs`; the web host's `events.rs`; `cambium/src/runner/`; `sprigging/src/lib.rs`.

Illustrative:

```rust
pub enum A11yAction {
    Click, Focus, Increment, Decrement, Expand, Collapse,
    SetValue(f64), SetText(String), ReplaceSelectedText(String),
    SetTextSelection(CaretSelection),
    ScrollIntoView(ScrollAlign),
    ScrollTextIntoView { byte: usize, align: ScrollAlign },
    ShowContextMenu,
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
| ScrollIntoView, ScrollTextIntoView | Rootstock's scroll request, for a control or for one letter of a field | `Unchanged` when already in view |
| ShowContextMenu | the handler behind the secondary press and the menu key | `Unhandled` |

- An action is advertised only when this table gives it somewhere to go. Click is the exception: Genet advertises it by role, and what handles a click cannot be read from the DOM. A click nothing takes is reported `Unhandled`, and CF8's checker finds the controls that offer one.
- `on_step`, `on_expand`, `on_context_menu` and `on_leaf` mark their element (`data-cambium-on-step` and so on), and so does anything the keyboard can reach (`data-cambium-focusable`). Rootstock reads the marks to advertise, and the runner reads its own handler table to dispatch.
- The runner's `dispatch_*` calls return the app's actions. `outcome()` says whether a handler ran; `Handled` rests on it.
- A disabled group disables the controls inside it, for assistive requests and for leaf events. What a press or a key does to a disabled control is CF3's rule. A subtree that is `hidden`, `inert` or parked is left out of the published tree, whatever the app's CSS says.
- A click from assistive technology carries no pointer position. Today it says (0, 0). A handler that needs a place uses the centre of the node.
- Text offsets are byte offsets on grapheme boundaries. The adapter converts AccessKit's run and character index, and drops a request it cannot convert.
- Rootstock owns this routing. That answers the diagnostics plan's open question "Who routes the wider action set now?", and its text changes when this lands.

The leaf event follows C6a: "a routed event for a live occurrence and generation: interaction ID, phase, local hit or semantic action, and cancellation reason as applicable".

```rust
pub struct LeafEvent {
    pub occurrence: LeafLifetime,
    pub interaction: InteractionId,
    pub phase: LeafPhase,     // Begin, Update, Commit, Cancel(CancelReason)
    pub input: LeafInput,     // Pointer, Wheel, Key, Semantic
    pub size: Size,
}

fn event(&mut self, event: &LeafEvent) -> Option<LeafAction>;
```

The leaf asks for the pointer with `request_capture` and keeps the press from the element with `prevent_default`, both on the event. The signature of `Leaf::event` did not change, so the two leaves that forward it in Woodshed still compile. `LeafAction` holds one typed value, and its `Debug` prints the type and not the value.

- Only an element marked by `on_leaf` gets events, so existing leaves behave as before.
- The leaf sees a press first. If it answers, asks for the pointer or prevents the default, no click, pointer or menu handler runs for that press. Focus still moves.
- With the pointer held, each move is an `Update` and the release of the same button is the `Commit`, wherever the pointer is. Other buttons do nothing meanwhile.
- Escape, losing the pointer, replacing or removing the leaf, and blocking or disabling it each cancel once. A leaf that was replaced hears nothing more; the app hears a cancel only for a gesture it had heard of.
- A wheel turn, a key and an assistive action are each one `Commit`. Tab never goes to a leaf. An assistive action goes to the leaf only when nothing on its element took it.

A leaf's paint sits inside an outer clip, and a splice whose clips, transforms, layers or shadows do not balance is refused with the leaf named (D22). This cuts what a leaf drew past its box until now, such as half a line's width at the edge.

**On the web:** a page is not told about assistive actions as such. WebKit turns a screen reader's step into an arrow key ([bug 213744](https://bugs.webkit.org/show_bug.cgi?id=213744)); Chromium's own handling was not checked. So a control that offers steps also answers the arrow keys, and scrolling into view stays the browser's own scrolling of the mirror. Text rows need a mirror element the browser can edit, which CF3 decides.

**Done when:** every row runs through the native queue and the web mirror and asserts that one handler ran and what was reported; a disabled, hidden or inert target is refused before any handler; a leaf gets begin, update and commit, exactly one cancel when capture is lost and nothing after it; a replaced leaf gets none of the old gesture; an unbalanced splice is refused.

### CF3. Text fields that can be read and edited from outside

**Where:** Rootstock `semantics/text/`, `owned_layout/text_measure.rs` and `document_projection.rs`; the native adapter's `text_positions.rs`; `cambium/src/controls/{field,form_field}.rs`, `controls/text_input/`, `styled_field.rs`, `ids.rs` and `runner/disabled.rs`; Genet `genet-livery/src/text/clusters.rs` and its Parley fork.

**Reading.**

- A field gets one text run child per painted line, split where style or direction changes. Runs carry `character_lengths`, `character_positions`, `character_widths`, `word_starts` and the links along a line. The field carries `text_selection`. Positions come from the layout that was painted.
- Runs exist on the native side only. `project_semantics` stays without them.
- The value and runs hold committed text. A composition in progress is not part of them.
- Only text within one screen of what the field shows gets positions. Farther text is published with its letters and words and without rectangles, and gets them when it comes near. Where a letter stands is a pure function of the text, the layout and what is on screen, so the kept tree equals a fresh one.
- A letter's place comes from one pass over the window's painted letters, whatever the number of fields:

```rust
// Genet, LiveryLayout
pub struct TextCluster<Id> { pub node: Id, pub range: Range<usize>, pub rect: TextRect, pub rtl: bool }
pub fn text_clusters(&self) -> impl Iterator<Item = TextCluster<Id>>;
pub fn shown_text(&self, node: Id) -> Option<&str>;
```

- Text whose painted form differs from the DOM's, as after `text-transform`, is published without positions.

**What a field is.**

```rust
pub fn field_element(input: &TextInput, mode: TextFieldMode, children: Vec<FieldChild>) -> FieldElement;

pub struct FieldSpec {
    pub label: String,
    pub placeholder: Option<String>,
    pub hint: Option<String>,
    pub error: Option<String>,      // the field is invalid while this is set
    pub required: bool,
    pub disabled: bool,
    pub mode: TextFieldMode,
}
pub fn text_field_with(input: &TextInput, spec: &FieldSpec) -> TextField;    // the field alone
pub fn form_field(input: &TextInput, spec: &FieldSpec) -> impl View;         // with its label, hint and error
```

- Read-only and secret belong to the input (`set_read_only`, `set_secret`), because every way into the text passes through it.
- The error is linked with `aria-describedby`, after the hint, and only while the field is invalid. It is not also named by `aria-errormessage`: no native adapter of AccessKit passes that on, and a browser's screen reader would read it twice.
- `with_ids(|ids| view)` gives a view's parts ids of its own, kept while the view lives. Two copies on a page never share one.
- A password field shows and publishes one U+2022 per grapheme. `shown_text()` is what may leave the input. `text()` alone gives the secret away, so nothing but the app calls it. Copy and cut do nothing, `Debug` leaves it out, and styles are ignored.
- A field's text stays in one piece in the DOM unless a drawn caret, a composition or a replaced selection stands in it. It used to be cut in two at the caret, which made every caret move an edit.

**Disabled**, as in HTML. An element with the `disabled` attribute, whatever its value, takes itself and everything inside it out of use:

| | |
| --- | --- |
| A click | Nobody hears it, not even what is around the control |
| Pointer and wheel | The nearest handler above it |
| Hover | Still heard, so a tip can explain |
| A key | Skips handlers on it and inside it, and reaches those above |
| Tab | Passes it over. From a control disabled while focused, Tab goes on from its place |
| A press | Leaves the focus where it is |
| Value, step, open, context menu and edit requests | Refused |

`aria-disabled` alone says so to assistive technology and refuses its requests. Presses and keys still reach the app, because Knot and Turnstone answer a press on such a control with the reason.

**Copy, cut and paste.** The host holds one clipboard and hands it to the key event, so `TextInput::apply_key` serves every field, including those an app wrote itself. The desktop opens Genet's system clipboard at first use and keeps it. The web answers the browser's own `copy`, `cut` and `paste` events. A field that is read-only copies, a secret one does neither.

```rust
pub type SharedClipboard = Rc<RefCell<dyn backstep::Clipboard>>;
impl KeyEvent { pub fn with_clipboard(self, clipboard: SharedClipboard) -> Self; }
```

**The caret by what is painted.** Up and Down go to the painted line above or below and keep the place across they started from. Home and End go to the ends of the painted line, and with Ctrl to the ends of the text. Page Up and Page Down go by what the field shows. Left and Right follow the eye where text runs right to left, and leave plain left-to-right text to the field. A press lands on the nearest letter of the nearest line. All of it reads the letters that runs are measured from, so a caret and a screen reader agree on what a line is.

**Input methods.** `HostWindow::set_text_input(Option<TextPurpose>)`, with `TextPurpose { Plain, Password }`, replaces a plain on and off. A password field turns the input method off on Windows and X11. On macOS and Wayland it stays on, marked as a password, because dead keys depend on it. A read-only or disabled field asks for none. Focus moving to another field commits what was being composed in the one it left. The key trace leaves out the key and its text while a secret field has the focus.

**On the web** a text field is mirrored as an `input` or `textarea` the browser can edit. `beforeinput` becomes a text command and is prevented, composition keeps its events, and an edit that arrives without one becomes `ReplaceAll`. A password's mirror holds mask characters and turns completion off.

**Done when:** reading by character, word and line gives the right strings and rectangles over emoji, combining marks, Chinese, right-to-left text and a wrapped line; a selection set from outside moves the caret; replacing the selection makes one undo step; a read-only field refuses; a search of all four outputs for a typed password finds nothing; text goes to the system clipboard and back from the keyboard on both hosts; Up, Down, Home and End follow a wrapped line; and a browser's input method composes into a field.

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

**Needs:** CF1 for what is published, CF4 for menus and popovers, and D1 for callers in other repositories.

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

**Needs:** D3.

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

**Needs:** D1.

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

**Needs:** D2.

### CF12. Cheaper action handling and publication

- `admit_a11y_request` projects the whole window for every request. When the published inputs have not changed, it looks the node up in the retained tree.
- `a11y_inputs` returns nothing as soon as the window holds a leaf or producer, so such a window composes its whole tree at every sync. What each leaf and producer says joins the inputs: a leaf is asked again from the node it last described, and a producer by its revision, or by its semantics and child lifetimes when it has none. A leaf that is not in the window costs nothing.
- On the desktop nothing is composed until something asks. The window opens with a tree that holds only itself. The first request from an assistive technology wakes the host, which publishes the whole tree and keeps it current from then on. A client that reads once at that moment and does not wait sees only the window, as it already could before the first frame.
- Measured before and after: requests, publication and focus traversal at 5,000 nodes; text runs at 10,000 lines; the checker over the catalog.

**Done when:** a hundred requests against an unchanged window project it at most once; a window with an unchanged leaf skips composition as one without does; a window nobody has asked about composes nothing; and all three are asserted by counting projections, with timings in the receipts.

### CF13. Machine acceptance on native and web

- **Windows:** a UI Automation client in its own process opens a disclosure, picks a `select` option, types into a field, steps a slider and closes a dialog in the catalog, reading each result back.
- **macOS and Linux:** the same flows through each platform's accessibility API on a fleet machine.
- **Browser:** a published ARIA checker over the mirror DOM in Chromium, and the same flows by keyboard.
- `scripts/windows-actions-receipt.ps1` and `cambium-genet-web-host/examples/actions_page/run.mjs` already drive one shared page on Windows and in Chromium for the actions CF2 routes. These flows extend them.

**Done when:** each flow has a run on the platform it names, recorded as a machine run.

## Which phases share files

| Files | Phases |
| --- | --- |
| Rootstock accessibility, both bridges, Sprigging, Genet's model | CF1, CF2, CF3, CF12 |
| `cambium/src` controls, runner focus, sheets, catalog | CF4, CF5, CF6, CF7 |
| `uxtree`, Mandrake, Taproot | CF8, CF9, CF10, CF11 |

Lanes that split along these rows can run side by side. CF2 and CF4 both touch the runner's dispatch files.

## Decisions

Asked 2026-12-22 and answered together on 2026-12-23. The project coordinator put the three recommendations to Mark, and he wrote: "i will accept those recommendations". Each entry quotes the recommendation as he read it.

- **D1. Genet may change, and so may the callers that breaks in four repositories (Mark, 2026-12-23).**
  Asked which repositories this plan may change, and offered Genet only with broken callers listed
  for him, or Cambium only, he accepted "Genet, plus any callers it breaks in Turnstone, Cleromancy,
  Woodshed and Knot". Graphshell and Isocosm are not in it: a change that would break a caller there
  goes back to him first.
  Links: area accessibility · summary the conformance plan may change Genet, and the callers its changes break in Turnstone, Cleromancy, Woodshed and Knot
- **D2. Derived accessibility ids are hashed with FNV-1a (Mark, 2026-12-23).** Asked whether the
  hash behind `uxtree`'s ids is fixed (U4 of Graphshell's uxtree spine plan), and offered leaving it
  with ids that must never be stored, he accepted "yes, using FNV-1a. Every `uxtree` ID changes once,
  then survives compiler updates."
  Links: area accessibility · summary uxtree derives ids with FNV-1a, so they change once and then stay the same across compiler versions
- **D3. Apps follow the system's settings unless they override them (Mark, 2026-12-23).** Asked
  whether Cambium apps follow system contrast, text size and reduced motion by default, and offered
  opting in, he accepted "yes, with each app able to override".
  Links: area accessibility · summary Cambium apps follow the system's contrast, text size and reduced motion by default, and an app can override each

## Open questions

1. **Does a colour picker belong in CF6?** Not asked yet. No published pattern covers it, and settings rows edit colour as text today (`control-tokens.md`, "Setting kinds for tokens").

## Findings

All 2026-12-22, read from source and not run, unless stated.

Measured on ea026ad3 before CF2, in a debug build on Windows:

- Of thirteen AccessKit actions, the native adapter passed on three: Click, Focus and a numeric SetValue.
- A click on a `role=button` that nothing handles was reported as `Dispatched`.
- In a modal dialog the second Tab lands behind it. An assistive click on a button behind it runs that button's handler. The dialog is published with `is_modal` false.
- `select` changes the selection on each Down, and Escape leaves it changed. It publishes no value, controlled list or highlighted option, and its options have no position, set size or Click.
- With 500 buttons, one projection took 37 ms and ten focus requests 402 ms. With 5,000 it was 443 ms and 4.26 s: each request projected the window again.

Found by running CF2, 2026-12-23:

- Genet advertises Focus by role or `tabindex`. An element that only Cambium makes focusable, such as a group or a custom-painted control, was published without it, so nothing outside could focus it and no key reached it. It now carries a mark that Rootstock reads.
- The Windows adapter never sends Increment, Decrement, ShowContextMenu or ReplaceSelectedText. Those rows are tested from raw AccessKit requests through the native queue, and in the browser as keys and menu events.
- The Windows adapter does not say that something is offscreen. A row scrolled out of its list can only be told by its rectangle. Nothing sets AccessKit's `clips_children`, which would leave such rows out of the tree altogether.

Found by building CF3, 2026-12-23:

- Genet placed letters wrongly past 65,535 bytes of one text node, because its Parley fork kept a cluster's offset in 16 bits. It also recorded each letter of a shaped run once for every style in that run, each copy further right. Both are fixed in Genet.
- Typing one letter laid out the whole window: the attribute that carries a field's value counted as a change of style. A whole layout leaves no journal of what changed, so the accessibility tree was composed anew as well. A letter now lays out its field alone and sends that field's changes.
- Two limits of Genet's retained layout remain. A field that changes size with its text, and a field that is the page's outermost element, still lay out everything.
- A caret on an empty line, after a line break or at a soft wrap was drawn on the wrong line, and a move by word or line kept the side of the wrap it came from. Both are fixed.
- A press on something else moved the caret of the field that had the focus. It now moves only in the field that was pressed.
- An app names the field that has the caret through `HostHooks::focused_text`. A field it leaves out has no selection to publish, no drawn caret and no input method.
- No host reads the system clipboard, and no app gives a field one, so copy and paste do nothing in a text field today.
- The host's own caret movement overrides the field's. Its Home and End go to the ends of the whole text, also in a field of several lines, and Up and Down follow the text's lines rather than the painted ones.
- `<label for>` names only what HTML can label, which a `div` with `role=textbox` is not. `form_field` uses `aria-labelledby`.
- The default field border, `#8b96a8` on white, has a contrast of 2.99 to 1. WCAG 1.4.11 asks for 3 to 1. Moving the default look is its own decision (CF7).

Who outside Cambium uses what CF2 changed, by `git grep` and reading in Turnstone, Graphshell, Woodshed, Knot, Isocosm, Cleromancy, Genet, Mere and Eidetic:

- Turnstone's canvas reader tests use `A11yAction::Click` by value. Nobody uses `A11yDispatch`. Turnstone matches `cambium::Key` exhaustively, so it gained no variant.
- Woodshed has the only two `Leaf::event` implementations outside Cambium. Its waveform, notation, fretboard and note clock, and Isocosm's region map, paint without a clip of their own, so a mark at the very edge is now cut at the box.
- Turnstone, Knot and Graphshell pass whatever `TextCommand` they get to an editor, so the added `ReplaceAll` needs nothing from them.
- No test in Turnstone, Graphshell, Woodshed, Knot, Isocosm or Cleromancy compares whole Cambium markup, which the new `data-cambium-` attributes change. Redshank's tests in Woodshed check runs of neighbouring attributes. The focus mark is written after an element's other attributes, so it does not split them.
- Checked with `cargo check --all-targets` against this branch before the push, each on its own main: every workspace of Knot, Turnstone, Woodshed, Graphshell, Cleromancy and Isocosm compiles, except Isocosm's `shared/isometer`. That one stops in `cubecl-core` from crates.io, because its lock mixes 0.12.0-pre.3 with macros from 0.12.0-pre.4. Turnstone's web port is checked for `wasm32-unknown-unknown`.

Read from source:

- `map_parts` (`cambium-winit-a11y/src/lib.rs`) maps Click, Focus and finite numeric SetValue. Every other action returns `None`.
- In `accesskit_windows` 0.35.3, `set_expanded` sends Expand or Collapse, `IValueProvider::SetValue` sends text, `ScrollIntoView` sends ScrollIntoView, and selecting an item sends Click. In `accesskit_consumer` 0.39.3, `is_invocable` is false for anything that supports toggle or expand and collapse.
- Genet's `neutral_actions` (`genet-render/src/a11y.rs`) advertises Click for thirteen roles. Option, tree item, grid cell, row and column header are not among them, so selecting an option through UI Automation is refused as unsupported.
- `apply_a11y_requests` (`cambium-rootstock/src/frame/accessibility.rs`) reports `Dispatched` for a node whether or not a handler took it.
- `trait Leaf::event` is declared and never called; `LeafEvent` and `LeafAction` are empty.
- `select.rs` commits on every arrow key, publishes no value for its combo box role, and gives its options no ids.
- Genet's `genet-livery` has no `prefers-*` or `forced-colors` media query, so settings reach Cambium's sheets through Tabard's measures and themes.
- The WCAG, WCAG2ICT and Section 508 requirements above were taken from a summary of those pages rather than their full text. A threshold is checked against the source before it becomes a gate.

## Progress

Runs, counts and timings are in the [receipts](../../archive_docs/receipts/2026-12-22_conformance_plan_receipts.md).

- 2026-12-23: CF2 and CF12 landed on main, after the full test run and a compile check of the six repositories that use Cambium.
- 2026-12-23: CF2 runs end to end: every check passes on one page in Chromium and through UI Automation from another process on Windows. Its text rows on the web and selection through the native queue wait for CF3.
- 2026-12-23: the desktop composes no tree until something asks for one, asserted by counting. The Windows checks pass with it.
- 2026-12-23: CF12 built. A hundred requests against an unchanged window project it at most once, with and without a leaf, and an unchanged leaf or producer lets publication skip. Both are asserted by counting.
- 2026-12-22: plan written and the baseline taken.
