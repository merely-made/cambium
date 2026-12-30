# Standards conformance: controls, assistive technology, automation and diagnostics

**Status:** 2026-12-29: In progress. CF1 to CF12 are built. CF13 has run on Windows, Linux and macOS and in Chromium. The catalog now passes the native checks in both directions and the web mirror passes axe-core 4.14.1. See CF7 and the findings below for Turnstone and the application survey.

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

Read from source at 94d3bcb6, before any of this was built; the last six rows on 2026-12-23, when the plan was held against each criterion of WCAG 2.2 at levels A and AA. Findings has what was then measured. CF13 measures through the platforms themselves.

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
| A press can be called off (2.5.2) | A control acts when the pointer goes down, so letting go elsewhere does not stop it | CF5 |
| The focus can be seen (2.4.7) | The basic controls have no focus style. The sheets that do have one use `:focus-visible` and `outline`, and Genet knows neither | CF7 |
| Colour is not the only sign of a state (1.4.1) | An active tree row differs by its background alone, and an invalid field without an error text by the colour of its border | CF7 |
| A page fits a width of 320 px (1.4.10) | The narrow catalog page is 420 px | CF7 |
| A text says which language it is in (3.1.1, 3.1.2) | Nothing reads `lang`, and nothing is published. All three native adapters would pass it on | CF1 |
| A field says what it is for (1.3.5) | Nothing says it | CF6 |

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

`DocumentA11yNode` gains `relations`, `set`, `placeholder`, `role_description`, `key_shortcuts`, `language`, `numeric_step` and `numeric_jump`. `DocumentA11yState` gains `modal`, `busy`, `multiselectable`, `invalid`, `current` and `autocomplete`. Each is `#[serde(default)]`. Roles that fall to a generic container today get their own: tooltip, alert dialog, search, search box, meter, row group, complementary, banner, scroll bar.

| ARIA | AccessKit | Rule |
| --- | --- | --- |
| `aria-controls`, `aria-activedescendant`, `aria-errormessage`, `aria-details`, `aria-labelledby`, `aria-describedby` | `set_controls`, `set_active_descendant`, `set_error_message`, `set_details`, `set_labelled_by`, `set_described_by` | An id that names no node in the published tree is dropped and reported. AccessKit's consumer unwraps the lookup for `controls`, so a dangling one would panic |
| `aria-posinset` | `set_position_in_set(n - 1)` | One-based in ARIA, zero-based in AccessKit |
| `aria-setsize` | `set_size_of_set` on the container | The Windows adapter reads it from the nearest ancestor and ignores it on the item |
| `aria-level` | `set_level(n - 1)` | Headings do this already; tree items, rows and list items join |
| `aria-modal`, `aria-busy`, `aria-invalid`, `aria-current`, `aria-multiselectable`, `aria-autocomplete` | the setter of the same name (`set_aria_current`, `set_auto_complete`) | |
| `aria-placeholder`, `aria-roledescription`, `aria-keyshortcuts` | `set_placeholder`, `set_role_description`, `set_keyboard_shortcut` | |
| Step and page step of a range | `set_numeric_value_step`, `set_numeric_value_jump` | Windows SmallChange and LargeChange |

- `lang` is published on the element that has it, and the app's own language on the root. The web mirror writes both.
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

**Where:** Rootstock `semantics/text/`, `owned_layout/{text_measure,caret_motion}.rs`, `input/{focused_text,platform_text,cadence}.rs` and `document_projection.rs`; the native adapter's `text_positions.rs`; `cambium/src/controls/{field,form_field}.rs`, `controls/text_input/`, `styled_field.rs`, `ids.rs` and `runner/disabled.rs`; the desktop's `clipboard.rs` and `text_input.rs`; the web host's `field_text.rs`, `a11y/fields.rs` and `events/fields.rs`; Genet `genet-livery/src/text/clusters.rs`, its Parley fork and `genet-clipboard`.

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
- Inside `with_ids(child)`, `part("name")` and `parts([..])` stand for ids of that copy's own, kept while it lives. Two copies on a page never share one.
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

**Copy, cut and paste.** The host holds one clipboard and hands it along with the key event, so `TextInput::apply_key` serves every field, including those an app wrote itself. The desktop opens the system clipboard through Genet's `genet-clipboard` at first use and keeps it. Tests get one in memory, and scripts have the verbs `clipboard` and `clipboard-is`. A read-only field copies. A secret one takes a paste and gives nothing away, also when only the app knows that it is secret (`data-cambium-secret`, or `type="password"`).

```rust
pub struct SharedClipboard(Arc<Mutex<dyn backstep::Clipboard + Send>>);
impl KeyEvent { pub fn with_clipboard(self, clipboard: SharedClipboard) -> Self; }
pub struct AppCtx<'a> { pub clipboard: &'a mut Option<SharedClipboard>, .. }    // for an app that brings its own
```

**The caret by what is painted.**

| Key or press | Goes to |
| --- | --- |
| Up, Down | The painted line above or below, keeping the place across it started from. Past the first or last line, the start or end of the text |
| Page Up, Page Down | As far as the field shows |
| Home, End | The ends of the painted line, and with Ctrl the ends of the text. On macOS also Command and an arrow |
| Left, Right | Where the eye goes when text runs right to left. Plain left-to-right text is left to the field |
| A press | The nearest letter of the nearest line. Two take a word, three a paragraph, and a drag goes on by the same unit |
| A press with Shift | Extends what is selected |

All of it reads the letters that runs are measured from, so a caret and a screen reader agree on what a line is. The host only refines a move that the field made itself. A field or an app that has another use for Up and Down, such as a list of suggestions, keeps its keys.

**Input methods.** `HostWindow::set_text_input(Option<TextPurpose>)`, with `TextPurpose { Plain, Password }`, replaces a plain on and off. A password field turns the input method off on Windows and X11. On macOS and Wayland it stays on, marked as a password, because dead keys depend on it. A read-only or disabled field asks for none. A composition belongs to the field where it was begun: a press, or a move of the focus, leaves it there as text and has the platform forget it. The key trace leaves out the key and its text while a secret field has the focus.

**On the web** a text field is mirrored as a real `input` or `textarea` that holds the app's text, selection, look and scroll position, and the browser's focus goes into it. Letters are left to the browser, so dead keys, phone keyboards, corrections, input methods and autofill work as on any page. What it did is handed on:

| In the browser's field | In the app's |
| --- | --- |
| Letters at the caret, a line break, one letter deleted | The key for it, so an app's own handling of keys applies |
| Any other change | The changed stretch alone, in one step |
| A composition | The same composition, and one edit when it ends |
| A moved selection | The selection |
| Copy, cut, paste | The same, with the browser's clipboard |
| Undo and redo from a menu | The app's undo and redo |
| A change without the focus, as autofill makes | The whole text, by the way an assistive technology takes |

The app's field then says what both show, so a change that it refuses is gone from the browser's too. The markup holds the app's text as the default value. A password's field holds mask characters.

**Done when:** reading by character, word and line gives the right strings and rectangles over emoji, combining marks, Chinese, right-to-left text and a wrapped line; a selection set from outside moves the caret; replacing the selection makes one undo step; a read-only field refuses; a search of all four outputs for a typed password finds nothing; text goes to the system clipboard and back from the keyboard on both hosts; Up, Down, Home and End follow a wrapped line; and a browser's input method composes into a field.

**Needs:** CF2.

### CF4. Focus scopes, modality and hover content

**Where:** `cambium/src/{focus_scope,hover_content}.rs` and `runner/{layers,hover_contents,keyboard}.rs`; `overlay_surface.rs`, `popover.rs`, `detail_popover.rs`, `status_bar.rs`, `title_bar.rs`, `command_surface.rs` and `scope_navigation.rs`; Rootstock `input/resting.rs`, `owned_layout/scrolling.rs`, `frame/layout.rs` and `document_projection.rs`; the web host's `a11y/stops.rs`; Mandrake's `clicks.rs`.

```rust
pub struct FocusScope {
    pub contain: bool,
    pub restore: bool,
    pub initial: InitialFocus,   // First, Requested, Container
}
pub fn focus_scope(child, scope: impl Into<Option<FocusScope>>) -> FocusScoped;
pub fn on_dismiss(child, |state, OverlayDismiss| ..);
pub fn on_hover_content(child, |state, HoverContent { shown }| ..);
```

**What is open.** A scope is open for as long as its element is there and can be seen. The runner keeps the open ones in the order they opened.

- The last one that contains bounds Tab, spatial navigation and programmatic focus. Everything outside it is out of use: clicks, pointer and wheel, hover styles, keys, assistive requests and scripts are refused, and it leaves the accessibility tree. A refusal says why (`Unavailable::{Gone, Hidden, Behind, Disabled}`).
- An element marked `data-cambium-beside-modal` stays in use: `any`, as the window's own buttons, or `group`, as a row of buttons that each open a popover, for a scope that opened inside it.
- Opening remembers what had the focus. Closing gives it back there, or to the nearest thing around it that can still take it, one scope at a time. A menu item that opens a dialog and closes its menu hands on the menu's opener.
- The focus goes to the first control, unless something in the scope asks for it.
- Escape closes the topmost thing that listens, wherever the focus is, and nothing below it.
- `overlay_surface`, popovers and command surfaces use this. A `select` list does not contain the focus.
- What hangs off its opener stays between the sides of the window. Rootstock moves it back in after the layout, by margins at the end of its own style, so its styles go on saying where it belongs. One that is wider than the window begins at the left edge. Its height is left to the styles.
- What has a fixed position stays in its place in the window while the page scrolls under it: a dialog, the notices, the layer that takes a press beside a popover. A box scrolls with the boxes that hold it by CSS Positioned Layout, and only those cut it off, not all that it lies in. Genet says which they are (`carriers`), and Rootstock follows that for everything it measures.

**What a key or a request gives the focus to is scrolled into view**, by the least that shows it, as browsers do (CSSOM View, "nearest"). Something taller than its area stays where it is if any of it shows. A press scrolls nothing.

**Tab leaves the page's canvas on the web.** Past the last control the browser's own Tab goes on, and coming back in from either side lands on the first or the last control. Before, the canvas held on to every Tab, which WCAG 2.1.2 forbids.

**Hover content** has one contract, for every part of 1.4.13:

- It shows once the pointer has rested on its element, at once beside another that shows, and at once when a key brings the focus there.
- It stays while the pointer is over the element or the content, or the focus is there.
- Escape puts it away, moves no focus and closes nothing else. A press puts it away too, except on the content itself.
- It hides while something holds the pointer, and when its element goes, is hidden or falls behind a dialog.
- `HoverDelays { show, hide }` are settings, 500 and 300 ms.

A host asks `run_wakes` when it has to come back, and `IdlePolicy::WakeAfter` carries that. Parts of a control name each other with `part("name")` inside `with_ids(child)`.

**Done when:** Tab and Shift+Tab wrap inside a modal dialog; a click, key, assistive request and script step aimed behind it are each refused and reported; closing nested dialogs returns focus step by step, also when the opener has gone; and hover content passes each clause of 1.4.13 from the pointer and the keyboard.

### CF5. Existing controls, brought to their pattern

**Where:** in `cambium/src`: `value_range.rs`, `value_track.rs`, `slider.rs`, `range_scrubber.rs`, `carry.rs`, `divider.rs`, `split.rs`, `frisket/dividers.rs`, `resize_handle.rs`, `reorderable_list.rs`, `grid/`, `selected_items.rs`, `tree/`, `toolbar.rs`, `runner/{cells,toolbar}.rs`, and before them `list_navigation.rs`, `key.rs`, `runner/{labels,tab_order,focus_within}.rs`, `focus.rs`, `focusable.rs`, `select.rs`, `radio.rs`, `selection_bar.rs`, `tabs.rs`, `controls/toggle.rs`, `menu.rs`, `command_surface.rs`, `command_menu_bar.rs` and `hover_content.rs`; Rootstock's `input_types.rs`; the web host's `mirror.rs`; the catalog's `examples/support/{choices,menus,ranges,moving,grids,outlines}.rs`.

**What lists share**, so each rule is written and tested once:

- `ListNavigation { len, page, wrap, axis }` says where a key leads among the items that can be used. With Ctrl, Alt or Meta a key is not the list's. Menus step on disabled items, which then say why they are off. Other lists pass them over, as before.
- `TypeAhead { pause }` finds the next item that starts with what was typed. One letter over and over goes through the items that start with it, and a second's pause begins a new word. A host puts the time on each `KeyEvent`. Without one, every letter begins a new word.
- `with_ids` (CF3) gives a control's parts ids of their own, so two copies on a page never share an `aria-controls` target.
- The item that `aria-activedescendant` names is scrolled into view when a key or a click has moved it.
- `on_focus_within(child, |state, FocusWithin { within }| ..)` hears when the focus comes into an element or leaves it.
- `ValueRange { min, max, step, page, snaps }` says where a key leads from a value and fits what a request asks for. `ValueText` says a value as a number, a percentage, with a unit or by name.
- `Pick::{Only, Toggle, Through}` and `SelectedItems<Id>` hold what is selected, by names that items keep when their order changes. Ctrl and Shift mean the same in every list.
- What can be dragged can also be moved with two presses: one takes it up, the next puts it down (WCAG 2.5.7). Escape puts it back.
- `pop_up(child)` marks what opens from the element around it: the list of a select or combo box, a menu, a submenu, a popover's panel. The host keeps that and every tip in view. It measures the room that the window and the boxes around it leave, and where there is none it takes the other side: above a box at the lower edge, to the left of a menu at the right edge, with the menus further in after it. What fits on neither side takes the roomier one, gets lower and scrolls. It stays where it is while the page scrolls. An app marks a pop-up of its own the same way.
- `TileTree::moves(tile)` lists every way that a workspace pane can go: along its own tabs, into the pane on each side, into a new pane, out of the window. Each comes with the event that takes it there, the one a drag sends. `pane_move_items` makes the items of a menu from them, with `PaneMoveWords` in the app's language.
- A scroll bar is painted over its box and not over what has opened above it. A menu hides the stretch it covers and takes the presses there, and behind a dialog the bars of the page don't show.

**What Tab stops at.** An element with a `tabindex` below 0 can be focused by a press, a key handler or a request, and Tab passes it over, as in HTML. That gives each list one stop: the selected item, or the first that can be used. When an item with the focus goes away, the focus moves to its list's stop. When something else goes, or a press lands on nothing, Tab goes on from that place. `focusables()` still lists everything that can have the focus; `tab_stops()` lists where Tab stops.

**What a press on a label does.** It focuses the control and clicks it, for a real `label` element by `for` or by what it holds. A part of a control names the control through `data-cambium-focus-for`, as the options of a select box and the label of a form field do.

| Control | As built |
| --- | --- |
| `select` | The box is the `combobox` and its list lies beside it, never in it, since a combo box's content is its value. Keys move a highlight. Enter, Space, Tab, Alt+Up or leaving commits, Escape leaves the value alone. Page keys go ten, options can be disabled, and so can the box |
| Radio group, selection bar | One Tab stop. The arrow keys select where the pattern says so (radio buttons, tabs, segments) and only move in a row of filter chips |
| `tabs`, workspace panes | A tab's close button stands beside it, since a tab's own content does not exist for assistive technology. Tab goes from the open tab to its button. Delete closes and the focus goes to the tab that takes its place. Tab and panel name each other. `TabActivation` says whether arrows open a tab or wait for Enter, and a strip can stand upright |
| `checkbox`, `toggle` | A label is required, and `with_text()` shows it. `Checked::{Off, On, Mixed}`, with `Checked::of(others)` for a box that stands for several. `disabled`, `pressed` and `expanded` work on these and on buttons |
| Setting rows | Each control carries its setting's name, and the hint for an unset value is a placeholder instead of text |
| `command_menu`, `command_menu_bar` | One set of rules for both. Type-ahead, submenus of any depth, check and choice items, separators. Space switches such an item and the menu stays open (`CommandEvent::Toggle`), Enter also closes. Left and Right at the edge of a menu go on to the next title. The pointer highlights, and opens a submenu once it has rested on it for `HoverDelays::menu` (300 ms), so that a neighbour's stays open while the pointer crosses over to it. Shortcuts are published under ARIA's names. An app opens the bar's menu by setting `open` |
| `menu()` | Removed. `command_menu` covers it, and nobody called it |
| `slider`, `range_scrubber` | One set of rules for both, whoever holds the value. A drag previews and its release commits; Escape or a cancel goes back to the value before it. Steps and page steps, value text, upright, from the right, disabled. The pins of a scrubber are buttons beside it that go to their values |
| `split`, workspace panes | The line between two panes is a `separator` that takes the focus. Its value is the first pane's share, and it names and controls that pane. Arrow keys along its way move it, further with Shift, Home and End go to its ends, and Enter folds the pane and unfolds it again. The lines between workspace panes can be dragged now |
| `resize_handle` | Moves with the pointer, the arrow keys, Home and End. Width and height are values of their own for assistive technology |
| `reorderable_list` | Enter or Space takes an item up, the arrow keys move it and Enter or Space puts it down. Alt with an arrow key moves it at once |
| `grid`, projection table | `DataGrid` with one handler for everything: `GridEvent { at, act }`, where `act` is `Go`, `Sort`, `Fold`, `Open` or `Select`. One Tab stop; arrow keys, Home, End, Ctrl+Home, Ctrl+End and pages go through it. Rows or cells can be selected, with Ctrl+A for all. Enter goes into a cell that holds a control and Escape comes out; a cell that consists of one button or link lets that have the focus. The row with the focus stays while the others are scrolled away. Without a place for the focus it is a table to read, with a button in each header that sorts |
| Tree | A module of its own. Type-ahead, `*` opens what lies beside an item, one or several items selected, or the one with the focus. It tells the app what was pressed and what was entered |
| `toolbar` | One Tab stop for everything in it that is only ever pressed, with the arrow keys from one to the next, along a line or upright. A text field, slider or list in it keeps a stop of its own. The reading toolbar is one |
| `sectioned_list` | Its headings have a level, and a row tells the app the same by key as by press |

Left as they are, and open to a change:

- Arrow keys pass over disabled items outside menus. The patterns allow stopping at them too, which tells a person that they exist.
- `CommandState` keeps `selected`, `submenu` and `submenu_selected` beside the new path, because Isocosm sets them.

**When a click happens** (the coordinator's call, below). A press does at once what has to follow the pointer: it moves the focus and the caret, and reaches pointer handlers and leaves. The click comes with the release, to the nearest element that holds both what was pressed and what is under the pointer then. Letting go elsewhere, a cancel, or a drag that a handler has taken calls it off. Scripts and assistive requests click in one step as before.

No app loads `CONTROLS_CSS`, so a new look in `controls.css` needs a rule in each app that uses the control. The highlight in an open select box is one: Turnstone, Cleromancy, Woodshed with Hocket and Ringdown, and Knot each get it. Check boxes and switches are in `SHELL_CSS`, which they load.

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

A field can also name its purpose, from the list in WCAG 1.3.5 (name, email, one-time code and so on). The web mirror writes it as `autocomplete`. AccessKit has no property for it.

- Each is a state that an app keeps, such as `NumberField` or `ComboBox<Id>`, and a function that draws it. What a control says of itself is in the state too (`NumberWords`, `ComboWords`), in English until an app says otherwise.
- A number, a date and a combo box take what is typed only once a person is done with it: by Enter, by leaving the field or by a step. What can't be read stays in the field, which then says what is wrong with it.
- `NumberFormat` and `DateFormat` read what they write. `DateFormat::of_locale("de-CH")` has the order, the first day of the week and the names of days and months from Unicode's CLDR, and `cambium_winit::preferences::region()` says which language and place the system is set to.
- Notices show for eight seconds, three at a time, and an app can change both. None goes while the pointer is on one or one has the focus. One with an action stays.
- A dialog starts on the first thing in it that takes the focus. An alert dialog, and one with an answer that takes something away for good, start on the answer that leaves everything as it is.
- The focus stays in a combo box's field, and `aria-activedescendant` says which option the keys have come to. The command palette is built the same way, so its field has input methods, the clipboard and a selection. It is `command_palette` in a dialog now. `command_surface` keeps the menus and the small picker, and `action_list` is a palette of commands that lie in no menus.
- A list box builds all its items. For thousands, a `DataGrid` of one column is better. A tree grid is a `DataGrid` whose bands are `GridBranch`es.

**Done when:** each is in the catalog in every state with its keys and attributes tested, works by pointer, keyboard, assistive request and script, and CF8 finds nothing.

**Needs:** CF3, CF4 and CF5's shared pieces.

### CF7. System settings, contrast, size and direction

**Where:** `cambium/src/preferences.rs` and `preferences/rows.rs`, `cambium-winit/src/preferences/`, `cambium-rootstock/src/host/preferences.rs`, `cambium/src/runner/focus_cue.rs`, `cambium-rootstock/src/owned_layout/interaction.rs`, Tabard's `appearance.rs`, the catalog's `examples/support/preferences.rs`.

```rust
pub struct Preferences {
    pub motion: Motion,               // Full, Reduced
    pub contrast: Contrast,           // Normal, More, Forced
    pub scheme: Option<Scheme>,       // Light, Dark
    pub text_scale: f32,
}

pub struct PreferenceChoices {        // what an app has fixed; None leaves it to the system
    pub motion: Option<Motion>,
    pub contrast: Option<Contrast>,
    pub scheme: Option<Scheme>,
    pub text_scale: Option<f32>,
}
```

As built, in Cambium:

- `cambium_winit::preferences` reads the system and watches it: the registry and system parameters on Windows, `NSWorkspace` on macOS (which has no text size to read), the desktop portal on Linux, media queries and the browser's font size on a page. A host asks its window, so a window in a test can say anything.
- `PreferenceChoices` holds for every window of the app. An app gets the outcome in `AppCtx::preferences` and what the system says in `AppCtx::system_preferences`, sets its choices through `AppCtx::set_preferences`, and hears of a change through `AppCtx::preferences_changed`.
- A sheet sees them as `prefers-reduced-motion`, `prefers-contrast`, `forced-colors` and `prefers-color-scheme`. Text size multiplies the window's scale, so everything grows with it. An app whose design is made to fit its window keeps its own size unless it chooses one.
- `preference_rows` draws a row for each preference in an app's settings. The first choice is "As in the system" and says what that is. Its look is in `SETTING_ROWS_CSS`, which an app with a look of its own can load without the rest of `CONTROLS_CSS`. `choice_row` draws any other setting with a few choices the same way, and `PreferenceChoices::setting` gives an app with rows of its own what is in one.
- An app keeps one `AppPreferences`: what a person chose in it and what the system says. `AppCtx::follow_preferences`, called from the hooks for a frame and after an event, keeps both sides up to date. `AppPreferences::now` is what the app should look like.
- Tabard's `resolve_theme_choice_in` takes a `SystemLook`: more contrast brings the high-contrast theme of the same mode. `resolve_theme_in` does the same for a theme that an app already holds. Light or dark follows the system only where an app says so (`ThemeChoice::scheme_by_system`), since D3 is not about that.
- `tabard_workshop::AppLook` holds what an app looks like now, for the apps with a sheet of their own: the theme that says what that sheet says, the theme a person chose, and the preferences. `AppLook::theme` is the theme to show in place of the sheet, or none when the sheet is enough. `read_preferences` and `write_preferences` keep the choices in `preferences.json`.
- The checker (CF8) holds the catalog in each of Tabard's six themes, in light, dark and both high contrasts, at each density, at 320 px, at 200% text and from right to left. These two tests take minutes, so they run only when asked: `cargo test -p cambium-desktop --test catalog_conformance -- --ignored`.
- With less motion, Tabard's `motion` steps get shorter, which the shaped buttons go by, and a scroll bar goes at once instead of fading.
- What Tabard publishes keeps its contrast wherever it stands. The accent has 4.5:1 on the page, on a surface and on a raised one. Dimmed words have that under the pointer too, and the focus ring and strong borders have 3:1 on all four. Ink on the primary, secondary and tertiary colour has 4.5:1. A control uses the accent for whatever marks something, and the primary colour only as a fill with its own ink on it, since a theme's primary colour need not stand out on its page.
- Pelt keeps its choices there, beside its theme, and shows the rows in its Appearance drawer. Its chrome, its editor and the text follow the system while it runs, and light or dark does once a person picks "As in the system" there. Knot, Cleromancy, Woodshed, Hocket and Redshank do the same, each on its own main. Ringdown keeps no choices about its look.
- What has the focus shows it after a key or a request and not after a press, and a text field always does. Sheets ask with `:focus-visible`, and with `:active` for what is held down. When the keyboard leaves the window, or the page's part, the ring and the caret go with it. An app that lays its own trees out passes the same through `OwnedLayout::interact(dom, Interaction)`.
- Every control has the same ring, from two tokens, `--cambium-focus-ring-color` and `--cambium-focus-ring-width`. The [control tokens](../technical_architecture/control-tokens.md) say which colour it has where. Genet's own ring shows where a sheet has none.
- The default border of fields, lists and panels is `#788396` instead of `#8b96a8`, so it stands out at 3 to 1. A selected tree row has a bar beside it as well as another background.
- An app says `dir="rtl"` on its root or on any part, and `dir="auto"` works too. The sheets place everything from the side where lines begin, with logical properties, and mirror what has a direction under `:dir(rtl)`.
- The runner hands each key and pointer event the direction of the element it is for. `KeyEvent::reading_key` changes Left and Right places in a right-to-left part, and `PointerEvent::from_start` measures from the side where lines begin. Lists, trees, grids, sliders, menus, calendars, dividers and the corner to resize ask for those, so a control takes no direction of its own.
- The catalog has a switch, "Read from right to left", which turns it round while it runs.
- A state that colour shows is shown a second way as well: the highlighted row of a menu bar's menu has a bar beside it, and the border of a field with a mistake is twice as thick. The checker's rule `state-visible` (CF8) looks for what is missing.

- Pelt's toolbar, tabs, dividers and drawers take the keyboard. F6 leads there and back, and Tab, the arrow keys, Enter, Space, Delete and Escape do there what they do in Cambium's own controls. The keyboard's focus and a screen reader's are one and the same.
- Pelt's tabs move from a menu as well as by dragging. "Move" in the toolbar opens it for the pane in front, and the Menu key, Shift+F10 or the other button of the mouse on a tab. The focus goes along with the tab.

- A box whose content extends to the left has a negative horizontal scroll offset at that end. Genet supplies the range and direction. Rootstock keeps CSS offsets for drawing and input, and measures a thumb's position and reachable edges from the physical left or top (D9).
- Turnstone offers the three choices in Appearance. Each follows the system until set. Mere's Pandect stores only the overrides (D6).

Still to come:

- In Pelt the text of the viewer for a single document doesn't follow the text size, and a document isn't told about contrast and motion: a Genet session takes a preferred colour scheme only.
- Pelt draws its toolbar from a copy of a Cambium page that has no handlers, so its address and its search field take letters and Backspace only. On a Rootstock host they would be Cambium's text fields.

**Done when:** changing each setting on Windows, macOS, Linux and in a browser changes a running catalog, an app override wins, and the catalog passes contrast and target checks in every Tabard theme and density, at 200% text, 320 px wide and right-to-left.

**Needs:** D3.

### CF8. A conformance checker

**D7 follow-up (2026-12-30).** Native lint checks visible text and
controls on both sides of a tree join. Inherited hiding and a transparent
mount do not require geometry. Always check structure, envelopes and
action routes. These are native lint rules, separate from Workshop CF8.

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
| What has the focus looks different from when it has not | 2.4.7 |
| A state shows to someone who can't tell colours apart | 1.4.1 |
| All of a control can be scrolled to, and a window that scrolls down doesn't scroll sideways | 1.4.10 |
| Words show to their end, and no others lie over them, also with more space between letters and lines | 1.4.4, 1.4.12 |
| The tree says which language it is in | 3.1.1 |

A finding names the rule, node, authored key, role, name and measured value. A waiver names the rule and node, and carries a reason.

- The rules that need only the tree are in `uxtree::conformance`. What has to be measured in a window comes from Rootstock's `conformance`: contrast, the size of targets, what covers a control, and which offered action nothing takes. `Host::conformance` and the desktop harness's `conformance` give the report.
- Contrast is worked out from the paint list, letter by letter and edge by edge, against what is painted below. A picture, a gradient or a filter leaves that open, and the report says how much was left out.
- In a script `conforms` checks the window as it stands, and `conforms in <control>` one control with all that is in it, such as a dialog that has opened. `waive <rule> <control> because <reason>` before it excuses one fault, for the next check only, and a waiver that excuses nothing fails. The report is in the lane's receipt.
- With `MANDRAKE_SURVEY=1` a script checks the window at each `capture` as well. The receipt has what that finds, and nothing fails by it, so the scripts that the apps have already tell how their windows stand.
- The component catalog passes at both widths, and its script checks each state that it brings up. Its native tab lists also hold the buttons that close their tabs (D8). The specimen button named Focused is always drawn with its focus ring. Those are the exceptions. Genet now draws the dots that a short tab asks for (`text-overflow`), and D9 lets a right-to-left table reach its last column.
- All of a window is looked at, also what has to be scrolled to. For that the checker scrolls a layout of its own, so nothing moves on the screen. A small target is compared with what was in view together with it, and with a part of something only where that part is.
- What no scrolling shows is worked out from the boxes around a control: what each of them cuts off, and how far it scrolls. Where an app takes the wheel itself, as a grid does for its rows, what its boxes cut off counts as shown, unless they scroll by their style. Of controls that lie in each other only the outermost is named. A window narrower than 320 px may scroll both ways, and of any other the parts that are too wide are named.
- Words are cut off where a box that doesn't scroll ends before their last letter, or takes a part of their height. Dots at the end of a line (`text-overflow`) excuse that, as W3C's explanation of 1.4.12 does. So does a field, whose words move with its caret, and a box that its own style makes no more than 2 px wide or high, which hides them on purpose. Two lines lie over each other when letters share a third of their place and nothing opaque is painted between them.
- Each stop of the Tab key gets the focus in that layout, is brought into view, and is painted with its ring and without. A button with a drawn shape draws its ring itself, so the checker draws it again with the focus and without. No difference is a fault (2.4.7), and so are a ring under 3 to 1 (1.4.11) and a stop that lies altogether under something else (2.4.11). A text field is excused from the first two: it shows a caret.
- A tab, option, row, button or field that is selected, pressed, checked, current or invalid is held against the nearest one beside it that isn't, along both edges and through the middle. They have to differ by 3 to 1 somewhere (WCAG's G183), or by a sign or the weight of their words. A field that says in words what is wrong with it is excused.
- A ring outside a control has the theme's focus colour. One inside a filled or clipping part lies inside it (`outline-offset: inset`) and has the colour of its text.

**Done when:** each rule has a tree that passes and one that fails, the catalog test runs the checker over every state, and a Mandrake step runs it on a live window and writes the findings into the report.

#### Turnstone Workshop follow-up (2026-12-29)

Apply D7 to the shared Tabard Workshop. Done when its font editor and
authored sheet at both widths pass the window checker with the preview
content intact, the real controls still operable and no new waivers.
Check in the shared host as well as in Turnstone. Record shell results
separately in Turnstone's architecture plan.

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

A ring for each window, under the command surfaces plan's D5: "Redact before insertion, including free text, composition, URLs, argument values, secrets and private names. Show eviction and dropped events." `cambium::history` has the records and the ring, Rootstock fills it at every way in, and `history_view` shows it to a person.

```rust
pub struct InteractionRecord {
    pub sequence: u64,
    pub since_start: Duration,        // its first step; `until` is its last
    pub until: Duration,
    pub took: Duration,               // to answer all of them
    pub route: Route,                 // Pointer, Keyboard, Composition, Assistive, Script
    pub step: Step,                   // a kind and counts, never characters
    pub target: Option<TargetRef>,    // a role and the app's own key; an item by its place
    pub outcome: Outcome,             // handled by what, unchanged, unhandled, stopped by what, cancelled
    pub frame: Option<u64>,           // the first one shown after it
    pub detail: Option<Detail>,       // only while details are kept
}
```

- One thing done is one record: a click with its press, a drag, a run of one key, what was typed in one go. `Step` has the counts.
- What is typed is a number of letters. In a field that hides its text it is not even that, and how long it took is left out too.
- A part goes by its role and by the key that the app gave it (`data-key`, `data-tabkey` or `id`), if that is made of ASCII letters, digits and `-_.:`. An item of a list, a menu or a table goes by its place, because its key can be a name or an address. `data-cambium-private` keeps the keys of all that is in an element out. No accessible name gets in.
- What is done on the way to something else belongs to that. A press and its click are one record unless something answered the press. A button that is let go elsewhere says so.
- `HostOptions::history` has the limits: 256 records, 48 letters of a key, ten minutes. Without records or without time there is no history. `evicted` counts what had to go, `left_out` what never had a record: moves of a pointer that held nothing, and keys that say nothing alone.
- Details (where the pointer is, each of its moves, the letters of shortcuts) are kept only after `History::arm`, never typed text. Every window begins without them. There are no snapshots and no replay.
- `CAMBIUM_HOST_KEY_TRACE` and `CAMBIUM_HOST_PERF_TRACE` write each record as one line to stderr, so what is typed doesn't get there any more.
- An app reads it as `AppCtx::history`, a test as `Harness::history`. A Mandrake script that fails writes the last eight steps to its receipt.
- `history_view` says how much is kept and where, shows for as long as details are kept, and has buttons to stop and to clear. It sends nothing again.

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

**Linux X11, 2026-12-27.** A cold graphics cache can leave the first
frame pending well after the accessibility adapter is ready. The desktop
host installs the accessible window root immediately and maps the X11
window after the first successful presentation. It requests a redraw on
mapping. The [native input test](../../../crates/cambium/cambium-genet-winit-host/src/headed_tests/input_snapshot.rs)
checks the window on the X server before collection and after presentation,
then exercises input against the displayed frame.

### CF13. Machine acceptance on native and web

- **Windows:** a UI Automation client in its own process opens a disclosure, picks a `select` option, types into a field, steps a slider and closes a dialog in the catalog, reading each result back.
- **macOS and Linux:** the same flows through each platform's accessibility API on a fleet machine.
- **Browser:** a published ARIA checker over the mirror DOM in Chromium, and the same flows by keyboard.
- `scripts/windows-actions-receipt.ps1` and `cambium-genet-web-host/examples/actions_page/run.mjs` already drive one shared page on Windows and in Chromium for the actions CF2 routes. These flows extend them.

As built:

- The desktop example `catalog` (`cambium-genet-winit-host/examples/catalog.rs`) opens the catalog in a window. It follows the system's contrast, text size and motion, and light or dark, unless its rows for them say otherwise.
- `scripts/windows-catalog-receipt.ps1` operates it through UI Automation, and `scripts/linux-catalog-receipt.py` through AT-SPI, each from a process of its own. The Linux script starts a private session for it, with a compositor, a bus and settings of its own, so it can change contrast, text size and motion there and touches nothing of the person's.
- On macOS another process needs a permission that only a person can give. So `catalog --operate` asks its own window, through what it answers to NSAccessibility. A program that a shell starts doesn't become active there, and its window never has the keyboard, so `scripts/macos-catalog-receipt.py` opens the catalog as an app.
- `cambium-genet-web-host/examples/catalog_page/run.mjs` does the same in Chromium with keys alone and reads the results in the mirror. With the path of axe-core in the variable `AXE` it also runs that checker over the mirror.
- A check looks at what a person would hear or see next. Where a platform doesn't pass on that something is expanded, it looks for what opened.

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

D4 and D5 were asked on 2026-12-23 and 2026-12-24. He answered both on 2026-12-24: "i will accept the recommendations".

- **D4. Netrender's portable renderer may learn shadows (Mark, 2026-12-24).** Asked whether this
  plan may change Netrender so that its portable renderer draws rounded and blurred shadows itself,
  he accepted yes. It refused the whole frame, and Rootstock drew those shadows as shapes for
  everything Cambium paints. Drawn in Netrender, a producer's own blurred shadow works too, and so
  does an app that draws without Rootstock.
  Links: area rendering · summary Netrender's portable renderer draws rounded and blurred shadows itself, and the conformance plan may change it for that
- **D5. Three small fixes in Inker, Isocosm and Graphshell (Mark, 2026-12-24).** D1 names none of
  the three. Asked for these fixes and nothing more there, he accepted yes. Inker builds
  accessibility nodes by hand in three places, which stop compiling once Genet's nodes say more
  (CF1): they name what they set and take the rest from `DocumentA11yNode::new`. One Isocosm test
  presses without letting go, and fails once a click comes on release (CF5). Graphshell counts a
  page's waiting DOM changes to tell whether the page moved under a mod, so typing into a page's
  field counts too: Genet's `page_changes()` counts only the page's own.
  Links: area accessibility · summary the conformance plan may make three small fixes, one each in Inker, Isocosm and Graphshell

Inker's and Graphshell's fixes are on their mains. Isocosm's is not needed any more: another session removed that test on 2026-12-25, and Isocosm's scripts press and let go.

- **D6. Keep Turnstone's overrides with its application settings (Mark, 2026-12-28).**
  Refines D3: "Authorize the optional group and Turnstone wiring once the files are free".
  Mere's Pandect stores one optional group in `ApplicationSettings`. Turnstone offers contrast,
  text size and motion. Each follows the system independently until set. Choosing the system for
  all three removes the group. Theme mode and UI zoom keep their own settings.
  Links: area accessibility · amends conformance D3 · summary Turnstone keeps its three optional overrides in Pandect
- **D7. Check Turnstone's two hosts separately (Mark, 2026-12-28).**
  Applies CF8: "Run native lint at all 374 captures plus the two capture-free scripts, and run CF8 on its Mandrake Workshop separately".
  Turnstone's Taproot shell checks its composed accessibility tree. Only the Workshop runs
  Mandrake's window checker. Of the 374 pictures in the 93 scripts, 371 are shell
  pictures. The other three belong to the two Workshop scripts driven by
  `frame_appearance` and `tabard_application`. Report the two sets of findings separately.
  Links: area accessibility · summary Turnstone checks the native shell and the Workshop by their own routes
- **D8. Keep close buttons beside the tab list in the web mirror (Mark, 2026-12-28).**
  Refines CF5 and CF13: "Place the close buttons immediately after the tab list in the web
  accessibility tree, keeping their visual positions, names, Tab and Delete behavior".
  The web mirror changes their parent and adjusts the coordinates relative to that parent.
  The canvas still draws each button beside its tab. Tab reaches the open tab's button,
  and Delete on the tab closes it.
  Links: area accessibility · summary the web mirror puts close buttons after their tab list

- **D9. Follow Genet's signed scroll range (Mark, 2026-12-29).**
  Refines CF4 and CF8: "Authorize this thread to extend Genet’s scroll range and Cambium’s consumption after checking M4 ownership".
  The layout work on M4 already supplied the direction in Genet. Use it when scrolling,
  revealing a child, resizing, drawing and dragging a thumb, and deciding which words can
  be reached. Test the left end of an overflowing right-to-left panel through each input.
  Links: area accessibility · summary Rootstock uses Genet's range and direction to reach the left end of right-to-left content
- **D10. Investigate the missing Turnstone checks separately (Mark, 2026-12-29).**
  Refines D1 for the two D7 failures only: "Authorize a separate Turnstone investigation into both failures and a rerun, after checking ownership".
  Check who owns the affected files before investigating the second window that
  stops presenting and the Inspector that stays at Ready when asked to save.
  Rerun the affected scripts and count checks at the requested states.
  Links: area accessibility · amends conformance D1 · summary investigate Turnstone's second window and source saving separately and rerun the missed checks

## Calls Mark has not made

The project's coordinator, another Claude, settled these two on 2026-12-23. Neither is Mark's approval, and both are easy to change back.

- **A click happens when the button is let go.** CF5 describes it. It is on main since 2026-12-25 as one commit that can be reverted alone. What runs on Cambium's own hosts will feel slightly different: Turnstone's Companion and its smaller hosts, Graphshell's panels, Isocosm with Mesocosm and Eponym, Cleromancy, Woodshed with Hocket, Redshank and Ringdown, and Knot. A control acts when the button comes up, and letting go elsewhere calls it off. Handlers run in another order: pointer down, pointer up, then click. Turnstone's desktop window handles the pointer itself and sends its clicks on the press, so it stays as it is until it is changed there.
- **No colour picker for now.** It stays an open option for CF6. No published pattern covers one, and settings rows edit colour as text today (`control-tokens.md`, "Setting kinds for tokens").

## Findings

- 2026-12-30: [Native lint](../../../crates/forme/uxtree/src/lint.rs)
  checked only the local hidden flag. Servo can hide an entire subtree
  at its root. A plain graft is also transparent to AccessKit, but
  its guest is not. Neither case justifies skipping text runs, other
  generic containers or interactive mounts.
- 2026-12-29: The Workshop's repeated focus reports have two sources.
  The instrument frame used a secondary fill as its focus colour. Graph
  hit targets took their ink from the editor rather than the specimen
  behind them. The frame also used a divider for an input edge. Use the
  [workspace focus token](../../../crates/cambium/cambium/src/control_sheets/workspace.rs),
  the specimen's own ink and the theme's strong border. In the
  [previews](../../../ports/tabard/workshop/src/surface/previews.rs)
  Explore is a colour sample, not a command. The Rust example needs a
  nameable group. The Workshop itself supplies the language of its controls.

2026-12-29:

- Genet resolved text through its generated box in 97b4b67. A regression with a
  `display: contents` span in a fixed scroller failed before that change and passed
  after it (38fd3ed9). The optional preference group in Pandect is in cbf005a0d.
- Genet 28ab1d9 supplies the signed offset. With that change alone the horizontal thumb
  in a 100 px panel containing a 300 px row started at 0 rather than 200. With D9 a wheel
  reaches the left end at −200, the thumb returns to the right at 0, and revealing the
  leftmost child after that scrolls the panel alone.
- CF8 no longer needs the exceptions for the right-to-left history table and narrow
  tab labels. The negative control forces `text-overflow: clip` instead of dots and
  detects all four cuts. The progress label now wraps before it meets its value.
- CF8 in the apps found weak outlines on Hocket's Mute and Solo switches, lost
  words and multiple Tab stops in Redshank, small targets and unnamed controls
  in Woodshed, duplicate banners and names on roles that forbid them in Cleromancy,
  and controls without roles or a route to focus in Knot. Turnstone's native tree
  reports missing envelopes. Its Workshop has low-contrast focus marks on the
  light and dark buttons. These are findings in the apps, not a list of callers
  broken by changing Genet (D1). A script can fail its own assertions separately.
- D10 traced both interruptions to Turnstone. A waiting lens could starve
  the window that owned the pending frame (`src/shell/native_frames.rs`).
  A press on the Inspector overlay reached the Map behind it
  (`src/outer_frame/outer_frame_set_main_view_switch.rs`). After the fixes
  the shell reached every D7 check. Workshop remains a separate CF8 run.
  The accessibility findings and other scenario failures remain distinct.

2026-12-28:

- Turnstone's `shell/drive/impl_taproot_driveable_for_shell.rs` schedules a picture on
  `capture`. It calls the native checker on `lint-a11y`. Only `shell/appearance_receipt.rs`
  attaches a Mandrake lane, under `TURNSTONE_THEME`. A shell receipt without a conformance
  section therefore says nothing about CF8.
- CF4: where an absolute element is positioned by a box outside a scroller, that scroller
  neither clips it nor moves it. For a fixed element held by the window, revealing a descendant
  may scroll a box inside it but must preserve the page's offset. A submitted frame must keep
  its own hit geometry until the next frame is shown.
- CF8: the DOM parent of text is not necessarily a box. For example a span with
  `display: contents` inside a fixed, scrolling panel does not carry its text. Genet must
  resolve the carrier from the text's generated box. Treating a missing principal box as
  page ownership both missed real clipping and reported reachable words as lost.
- CF13: axe-core 4.14.1 found the same eight errors on all three renderers: four tab
  lists with buttons (D8), three description lists with terms and definitions presented
  as lists of items, and a main landmark inside a region. The mirror groups the terms
  and definitions and only adds its region if the page has no main landmark.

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
- No host read the system clipboard, and no app gave a field one, so copy and paste did nothing in a text field.
- The host's own caret movement overrode the field's. Its Home and End went to the ends of the whole text, also in a field of several lines, and Up and Down followed the text's lines rather than the painted ones.
- winit 0.31.0-beta.5 holds its window's lock while it turns an input method off on Windows, and an open composition would then wait for that lock. The desktop host has the composition given up first. Read in winit's source, not run.
- A control's name stood twice in the page's mirror, once as its own text and once in its parts, so a browser's reader had "Map Map" to say. Turnstone's web scripts allow for a repeated name; they match a single one as well.
- A browser's own handling of a letter carries autocorrection, text expansion and dead keys, so letters are left to it and come back as changes of the field.
- `<label for>` names only what HTML can label, which a `div` with `role=textbox` is not. `form_field` uses `aria-labelledby`.
- The default field border, `#8b96a8` on white, has a contrast of 2.99 to 1. WCAG 1.4.11 asks for 3 to 1. It is `#788396` since CF7.

Found by going through WCAG 2.2, 2026-12-23:

- Genet's selectors know `:focus` and `:focus-within` and not `:focus-visible`, so every rule that uses it is dropped. Its painter has no `outline` and no `text-decoration`. Apps draw focus rings themselves, with borders or inset shadows.
- `Host::click_again` ran the click handler and then the pointer handler, both on the press. It is `press_again` now, and the click comes with the release.
- Not named in this plan because they are met or are the app's to meet: 1.4.4, 2.1.1, 2.2.2, 3.2.2, 3.3.1, 3.3.2 and 3.3.8. Cambium's caret does not blink, and a password field takes a paste.

Found by building CF4, 2026-12-23:

- The web page's canvas took every Tab and gave none back, so a person on the keyboard could not leave it. WCAG 2.1.2 is level A.
- Scripts press where they say, but what is under the pointer is taken from the person's own. Once that one had left the window, a scripted press would have landed on nothing. A script's place now counts for its press alone.
- An app that matches on `IdlePolicy` has one more case to answer, `WakeAfter`. Turnstone's appearance editor and Pelt's workspace viewer were the only two.
- The first element of a window gets hover styles before the pointer has ever been over it, because its place starts at the corner. So it was before CF4 too.

Found by following a frozen page, 2026-12-23:

- Netrender's portable renderer refuses a whole frame over one shadow with rounded corners or a blur. The page then keeps its last picture, or none, while everything else on it goes on working. A web host uses that renderer when `wgpu_portable_scene` is set, and always on WebGL2. Turnstone's Companion is the one app that does.
- A selected radio button had such a shadow, and so had every open menu of the menu bar and every overlay panel. Netrender draws them on every renderer since D4, and the browser's console says why a frame was refused. A test draws the whole component catalog and an open menu.
- The same renderer still refuses text shadows, inverted or elliptical rounded clips, all but six blend modes, filters, masks, tiled gradients, image borders, and dotted or dashed lines. An app's sheet that uses one of these stops the page. Borders it cannot draw are drawn solid since 2026-12-24 (cambium-presentation D5).
- On the desktop a shadow without blur was drawn with square corners, and under the box too. Hocket, Redshank and Cleromancy make their focus rings of inset shadows, which follow a rounded control since D4.
- Genet makes no box for an `::after` in the flow whose content is empty, whatever size the sheet gives it. A positioned one works.

Found by building CF5, 2026-12-24:

- Genet drops `display: inline-flex`, so the titles of the menu bar stood below each other there and side by side in Chromium. The bar is a `flex` box as wide as its content now. Genet gets the value too.
- Genet draws a `::before` or `::after` with content only when it is inline or positioned. As an `inline-block`, or as an item of a flex box, it is missing. The arrows of disclosures and tree items in `controls.css` are of that kind, so in Genet they do not show.
- The catalog drew its workspace panes without their sheet. It loads `FRISKET_CSS` now.
- With one Tab stop to a list, a browser's Tab that comes back into the page's canvas stops at the open tab or the checked radio button of the last list, where it used to stop at the last button of all.
- Every app has its own sheet, and an `outline` in it did nothing in Genet so far. Once Genet paints outlines, `custom-leaf` in `controls.css` would have had a dotted line around each custom-painted control, so that rule is gone.
- Rootstock looks through a sheet for rules on `:hover` and `:focus`, to know which elements a change of either can restyle. It took `:focus-visible` for `:focus`. Genet's default ring is such a rule for every element, so each change of focus styled the element that lost it and the one that got it again. Only the exact name counts now.
- Genet gives the `overflow` of a page's outermost box to the window, as CSS does. A window whose outermost element is a text field or a scrolling box kept neither its own clip nor its own scrolling. Rootstock lets the window follow since 62510b17, which is not this plan's work. An app puts a scroller inside its outermost element.
- Words in an element without a role never reach UI Automation, NSAccessibility or AT-SPI. Genet lowers such an element to a plain container, and AccessKit's consumer leaves plain containers out, with what they are called. Only the web mirror has them. CF1 makes words nodes of their own.
- Genet's standards session (2026-12-24) takes over `inline-flex`, boxes for `::before` and `::after`, `calc()`, the states of form controls in selectors, and pointer events in pages. This plan changes only accessibility there.

Found by the checker, 2026-12-24:

- Genet offered the focus for a role alone, such as a menu item without `tabindex`, and a press on every slider. Nothing took either. It goes by HTML now, and Rootstock by what the views made focusable.

Found by building the rest of CF5 and CF7, 2026-12-25:

- After a drag the click still comes if the pointer is on what it pressed, as it is on a card that moves along. A pointer handler that has used the drag prevents the default when the button comes up.
- On a Windows checkout that turns line ends around, the catalog's pages differed from the ones in the repository, because `.gitattributes` did not name the style sheets that go into them. It does now.

Found by building CF6 and by the checker in the whole window, 2026-12-26:

- Genet paints of a `::before` or `::after` in the flow only its words, neither a border nor a background. A positioned one is painted. So the edge of a check box is an element of its own. Genet's standards session has boxes for both on its list.
- The box of a range scrubber that takes the pointer (`.range-scrubber-control`) is empty, so its height comes only from a sheet. An app that doesn't load Cambium's has to give it one. Cleromancy's could not be pressed until it did.
- While a dialog was open, only the dialog was published, and the element that says the language lies around it. So nothing in the dialog said its language. What stays in use now brings the language of what it lies in.
- The command palette's field offered to close its list, and nothing took that. The list is open as long as the palette is, so the request closes the palette, as Escape does.
- Genet took every outline for a change of layout. A step with the Tab key laid out part of the page again, and all of it when the control stood in a table: 49 ms and 1.5 s in a debug build of the catalog. An outline is only painted again now, in under 3 ms.
- Pictures of the new controls showed what their tests had not. A text field with nothing in it had no line, so a combo box without a placeholder was 18 px high and not 42. Cambium's sheet gives an empty field a line now; an app that doesn't load it has to do the same.
- An icon that opens a popover showed its name beside it wherever the title bar's sheet was missing. `Popover::with_tooltip` puts the name in a tooltip, for everywhere but a title bar.
- Genet takes a cell's padding off the width of its words, which don't have it, so the columns of a table that is no wider than its words touch. Its standards session has corrected that on its branch. The interaction history is as wide as its place, which leaves the columns room.

Found by the rule for words, 2026-12-26:

- With the spacing that a reader may set (WCAG 1.4.12) the words under a range scrubber lay over each other and reached past its end, and a pin was 17 px high, because its height came from its line. A pin is 24 px high and wide now, and its words stay within the track.
- From right to left the columns of the interaction history lay over each other. Genet keeps a table that is wider than its box as narrow as the box there, and puts the first column on the left. Cambium's sheet gives the table the width of its words. The order of the columns waits for Genet.
- Genet counts a box for scrolling where it was before `transform` moved it. A centred label at the end of a track could make a window scroll sideways by it. The pins start from the nearer end of the track for that reason.

Found by operating the catalog from outside, 2026-12-26:

- Genet refused a frame that took longer than five seconds, the app's own drawing included, and then every frame after it. A window that met this once, as on a busy machine, kept its last picture or none until it was closed. Genet waits for a late frame now and shows it when it comes. Its path for pages with WebGPU (`browser_frame.rs`) still gives up for good; only Genet's own Ortet uses that one.
- A program's main thread has 1 MB of stack on Windows. In a debug build the host held an app's whole state there several times over, so Woodshed's ran out as it started. The state is boxed now, and the copies are gone before the first frame. The catalog's view needed more than 1 MB as well, until its sections became functions of their own.
- `accesskit_windows` 0.35.3 passes on that a field is required, and its description, but not that it holds a mistake. A field's description says so in words.
- In a session without a keyboard no window has the focus, so the Linux script gives its private compositor one and presses Shift once.
- What a colour alone showed: the selected cell of a grid and a pressed button of a toolbar. Each has a frame now.
- The window host never told AccessKit that its window has the keyboard. The Windows adapter finds out by itself. On Linux and macOS nothing in a Cambium app was ever said to have the focus, so a screen reader could follow none of its moves. The host passes it on now, and so does it pass on where the window is after a move. Genet's bridge asks the window once as it is installed, which serves its other users too.
- winit 0.31.0-beta.5 can tell of a window's focus in the wrong order on macOS. An event that comes while another one is handled waits, and the next one overtakes it. A window that opened behind another app believed that it had the keyboard, and showed a caret. The host asks the window itself now. Turnstone, Pelt and Ortet have shells of their own, which still go by the events.
- A plain box that its author names was published with that name and without its words, so what a disclosure opens went unheard. ARIA allows no name on a box without a role. Genet publishes the words now, and the disclosure gives its panel no name.
- NVIDIA's Vulkan driver for Windows (`nvoglv64.dll`, 32.0.16.1088) can wait for itself for good. While it makes a device it holds a lock of its own and loads a library, for which it needs the lock of Windows' loader. When another thread ends just then, Windows holds the loader's lock and tells the driver, which wants its own. Rootstock's tests made 20 devices while test threads end all the time, and stood still in about one run of five. They share one device now. An app makes one as it starts, so it can meet this too, though rarely.
- Since those tests share a device, one of them failed now and then to read its picture back. A poll collects the callbacks of the whole device before it calls them. When another thread's poll had taken one along, the thread that waited for it came back with nothing, and Genet refused the picture. It waits for the callback now.
- A menu of the menu bar was narrower than its rows from right to left, so words lay over each other. It asks for the width of its rows now, which every direction gets the same.
- A `DataGrid` scrolls only when its app scrolls it. Of the catalog's two, one scrolled by keys alone and the other, with 10,000 rows, not at all. `DataGrid::with_scrolling` gives a grid the wheel, and a table the keys as well.
- Sliders, selects, setting rows and rows of tabs kept their width in a narrow window. They shrink or wrap now.
- What is open in a part of the page that cuts it off stayed where its styles put it when the window showed another piece of that part as it opened. It is placed in all of that part then.
- `overlay_surface` covers the area that its app names with a layer for the press that closes it. An area larger than its place made the window scroll sideways, as in the catalog, whose stage cuts it off now.

Who outside Cambium uses what CF2 changed, by `git grep` and reading in Turnstone, Graphshell, Woodshed, Knot, Isocosm, Cleromancy, Genet, Mere and Eidetic:

- Turnstone's canvas reader tests use `A11yAction::Click` by value. Nobody uses `A11yDispatch`. Turnstone matches `cambium::Key` exhaustively, so it gained no variant.
- Woodshed has the only two `Leaf::event` implementations outside Cambium. Its waveform, notation, fretboard and note clock, and Isocosm's region map, paint without a clip of their own, so a mark at the very edge is now cut at the box.
- Turnstone, Knot and Graphshell pass whatever `TextCommand` they get to an editor, so the added `ReplaceAll` needs nothing from them.
- No test in Turnstone, Graphshell, Woodshed, Knot, Isocosm or Cleromancy compares whole Cambium markup, which the new `data-cambium-` attributes change. Redshank's tests in Woodshed check runs of neighbouring attributes. The focus mark is written after an element's other attributes, so it does not split them.
- Checked with `cargo check --all-targets` against this branch before the push, each on its own main: every workspace of Knot, Turnstone, Woodshed, Graphshell, Cleromancy and Isocosm compiles, except Isocosm's `shared/isometer`. That one stops in `cubecl-core` from crates.io, because its lock mixes 0.12.0-pre.3 with macros from 0.12.0-pre.4. Turnstone's web port is checked for `wasm32-unknown-unknown`.

Read from source:

- `map_parts` (`cambium-winit-a11y/src/lib.rs`) maps Click, Focus and finite numeric SetValue. Every other action returns `None`.
- In `accesskit_windows` 0.35.3, `set_expanded` sends Expand or Collapse, `IValueProvider::SetValue` sends text, `ScrollIntoView` sends ScrollIntoView, and selecting an item sends Click. In `accesskit_consumer` 0.39.3, `is_invocable` is false for anything that supports toggle or expand and collapse.
- 2026-12-26, for AccessKit to add: on Linux `accesskit_atspi_common` 0.21.2 publishes neither that something is expanded, nor that a field holds a mistake, nor what a closed select box has chosen. On macOS `accesskit_macos` 0.27.3 doesn't say that something is expanded, and calls a heading's role "Heading" where browsers say "AXHeading". The checks of CF13 look at what opens instead.
- Genet's `neutral_actions` (`genet-render/src/a11y.rs`) advertises Click for thirteen roles. Option, tree item, grid cell, row and column header are not among them, so selecting an option through UI Automation is refused as unsupported.
- `apply_a11y_requests` (`cambium-rootstock/src/frame/accessibility.rs`) reports `Dispatched` for a node whether or not a handler took it.
- `trait Leaf::event` is declared and never called; `LeafEvent` and `LeafAction` are empty.
- `select.rs` commits on every arrow key, publishes no value for its combo box role, and gives its options no ids.
- Genet's `genet-livery` has no `prefers-*` or `forced-colors` media query, so settings reach Cambium's sheets through Tabard's measures and themes.
- The WCAG, WCAG2ICT and Section 508 requirements above were taken from a summary of those pages rather than their full text. A threshold is checked against the source before it becomes a gate.

## Progress

Runs, counts and timings are in the [receipts](../../archive_docs/receipts/2026-12-22_conformance_plan_receipts.md).

- 2026-12-30: D7 native lint reuses the structural walk for visibility
  through local children and guest roots. The Turnstone architecture
  receipt records the macOS Servo producer and consumer checks.
- 2026-12-29: The shared Workshop now passes CF8 in the native harness for the font editor's starting theme and the edited theme at both widths. The [Turnstone receipt](https://github.com/merely-made/turnstone/blob/main/design_docs/archive_docs/receipts/2026-11-02_architecture_plan_receipts.md) records the separate consumer run.
- 2026-12-29: D10 completed D7 coverage. The rerun checked the primary and lens windows and verified the Inspector's saves and refusals. It did not resolve the survey's accessibility findings.
- 2026-12-29: Fixed panels keep their position and hit targets. A scroll need not start on the left. The catalog and the web mirror pass without the old tab and table exceptions (24e655df). Turnstone's independent overrides landed in 87c11315. D6 to D9 record Mark's answers.

- 2026-12-26: The checker finds words that are cut off and words that lie over each other (WCAG 1.4.4 and 1.4.12), also with the wider spacing that a reader may set. A slider's pins and the interaction history are corrected by it. With `MANDRAKE_SURVEY=1` any script of an app checks the window at each of its pictures and tells what it finds.
- 2026-12-26: CF13 and the rest of CF7 and CF8 landed on main. Scripts work the catalog from outside on Windows, Linux and macOS and in Chromium, and what they found is corrected: a screen reader on Linux and macOS hears where the focus is, and a window on macOS says that it has the keyboard only when it does. Everything reads from right to left as well. A list or menu at the edge of the window opens where it can be seen. Two new rules look for states that only colour shows and for what no scrolling reaches. Pelt's toolbar, tabs, dividers and drawers take the keyboard.
- 2026-12-26: CF6, CF10 and the rest of CF8 landed on main. The new controls are number, search, password and date fields, a combo box, list boxes, progress bars and meters, notices, dialogs, tooltips, links, tree grids, and a command palette with a real text field, which Knot uses. The checker goes through the whole window and measures the focus ring, and the catalog passes in each state that its script brings up. A history of what was done in a window says how it was done and what came of it, and never what was typed.
- 2026-12-26: Pelt, Knot, Cleromancy, Turnstone, Woodshed, Hocket and Redshank follow the system's contrast, text size and motion. All but Turnstone have a row for each in their settings. An app needs two calls for it, `follow_preferences` and `preference_rows`.
- 2026-12-26: Knot, Cleromancy and Turnstone follow the click on release and the reworked controls, each on its main.
- 2026-12-25: the rest of CF5 landed on main, with CF7's focus ring, pressed look and system preferences, and the catalog's pass by the checker. A click comes when the button is let go, as a commit of its own.
- 2026-12-25: a menu or popover near the edge of the window stays inside it. Knot's "Open" stuck out by 21 px, and the focus going into it scrolled the whole window sideways.
- 2026-12-25: CF1, CF9 and most of CF8 landed on main, together with Genet's part and Inker's fix (D5). Scripts find controls by role and name, and the catalog is used that way from end to end. The checker's first pass over the catalog found some 50 faults; most are of controls that CF5 has yet to rework.
- 2026-12-25: every renderer draws rounded and blurred shadows (D4), and Rootstock's own shapes for them are gone.
- 2026-12-24: the first part of CF5 landed on main: menus, tabs, the select box, radio groups, selection bars, check boxes, labels, and one Tab stop to a list. Turnstone, Cleromancy, Woodshed and Knot follow with the look of an open list's highlight, and Turnstone and Knot with a few lines for check boxes and menu items that stay open.
- 2026-12-24: a change of focus styles nothing again unless a rule asks for it (dc8f129b). Since Genet's default focus ring, every one did.
- 2026-12-23: CF4 landed on main: dialogs that keep the focus and everything else inside, content that shows on hover with all of WCAG 1.4.13, scrolling to what gets the focus, and a page's canvas that Tab can leave. Every check passes in Chromium with each of the three renderers and through Windows UI Automation. Turnstone's one line for `IdlePolicy::WakeAfter` is on its main.
- 2026-12-23: a page with a selected radio button, an open menu or an overlay panel no longer stands still on the portable renderer. Found by Turnstone's Companion. Rootstock draws shadows as shapes for it, and the browser's console names what it refuses.
- 2026-12-23: the rest of CF3 landed on main: copy, cut and paste, the caret by painted line, double and triple presses, input methods on the desktop, and real text fields in the web page. Every check passes in Chromium and through Windows UI Automation, and text goes to Windows' own clipboard and back.
- 2026-12-23: CF11 and the first three parts of CF3 landed on main: reading, what a field is, and disabled. Every check passes in Chromium and through Windows UI Automation. Genet places letters past 64 KiB of text and lists where each is painted, on its own main.
- 2026-12-23: CF2 and CF12 landed on main, after the full test run and a compile check of the six repositories that use Cambium.
- 2026-12-23: CF2 runs end to end: every check passes on one page in Chromium and through UI Automation from another process on Windows. Its text rows on the web and selection through the native queue wait for CF3.
- 2026-12-23: the desktop composes no tree until something asks for one, asserted by counting. The Windows checks pass with it.
- 2026-12-23: CF12 built. A hundred requests against an unchanged window project it at most once, with and without a leaf, and an unchanged leaf or producer lets publication skip. Both are asserted by counting.
- 2026-12-22: plan written and the baseline taken.
