# Inspect → Customize in Cambium

**Status: plan, 2026-12-31.** The proposed inspector connects existing
controls, settings, style tables, influence trails and input routes. Turnstone already has
personal controls. The common inspector, part metadata and scoped editor
described here remain to be built.

A person points at **Clip** in Turnstone and sees what a click would do,
which notebook would receive the passage and why the button looks this
way. They can then change the label, move the control or give a long
press a different job. Inspecting the button never clips the passage.
The same experience belongs on a readout with no action at all.

[Design principle](#design-principle-for-the-stack) ·
[Walkthrough](#the-turnstone-experience) ·
[Stack boundaries](#how-the-stack-fits-together) ·
[Contracts](#from-a-pick-to-a-draft) ·
[Acceptance](#feature-targets-and-done-conditions) · [Findings](#findings)

## Decisions

- **D1. Restraint in the shared interface (Mark, 2026-12-31).** New
  principle for Cambium and its hosts. “hmm. i will say, the mockups are pretty candy ui to me. a little too, ehhh, cosmetic. but the idea is fine generally, although i certainly would prefer that we not caption or label every single command, button, or item with a question or gestural statement”

  Links: area Surfaces · draws on cambium-presentation D1 · plans inspect-customize · summary Keep everyday surfaces quiet and legible. Use concise names and put optional explanations in Inspect.

The composition rules live in
`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-14_command_surfaces_plan.md`.
Apply D12, D18–D20 and D25 for inspection, ownership, slots and scopes.
C6c and C6d cover personal controls and block panes. D39 and C6e cover
published parts, scoped CSS and structured layout and behavior edits.
This plan owns the toolkit interaction. Its labels, records and module
names are proposals. Turnstone's adoption lives in
`turnstone/design_docs/2026-12-30_personal_controls_plan.md`.

## Design principle for the stack

**Give the work the most space.** Apply D1 to Cambium's defaults,
host examples and contributed controls, from a Turnstone toolbar to a
Graphshell canvas or a standalone application. A familiar tool should
stay in a familiar place as the contents change. Let alignment, spacing,
type and a small number of distinctions carry the hierarchy. Reserve
strong contrast and color for information such as selection, focus,
change and danger. Avoid giving every value its own panel, badge, rounded
outline or shadow. Leave room for user themes and adjustable density.

**Name the thing or the action.** Use nouns for destinations and short
verbs for commands. A zoom control can read **120%** with familiar
step controls. A toolbar can use a recognizable symbol for **Clip**.
Keep the text when the meaning is unfamiliar, the target ambiguous or
the action consequential. Avoid permanent coaching, questions and
instructions to click, tap or drag. Put a shortcut beside its command
where useful. Explain a gesture in help or while using the tool.

| Surface | At rest | Available on inspection |
| --- | --- | --- |
| Reading toolbar | Clip | Source, destination, alternate action and shortcut |
| Map | Selected mark and connected path | Connections, provenance and field contributions |
| Workbench | Tab title and active divider | Forme, tile, source and placement rule |
| Owner view | Access | Rule, scope, dependencies and last confirmation |

**Show detail where the decision happens.** Reveal a cell boundary
when it becomes a drop target. In Inspect, follow the selected part
to its source or dependents. In a permission review, keep the actual
recipient, scope, effect and any pending change visible. A precise
**Block Knot on Desktop** is worth the space. Preserve warnings, errors,
unsaved state and recovery actions wherever a person needs them.

**Keep the semantics complete.** A command has a stable ID and an
accessible name even where it has no visible caption. Expose state,
value, disabled reason and keyboard action as appropriate. Keep visible
wording in the accessible name. Supply text through menus, keyboard
focus and touch-accessible inspection. Hover can supplement these paths.
Preserve hit areas, focus indication and contrast in compact layouts.
User styles and label preferences cannot obscure a required decision
or turn a cosmetic change into a different command.

## The Turnstone experience

### Pick without acting

Choose **Inspect interface** from the command palette, keyboard commands
or an element's context menu. A picker marks the control under the pointer.
Keyboard users can start on the focused control, then visit its parts,
parent and siblings in an equivalent tree. On touch, enter the picker
explicitly and tap once. Ordinary long press keeps its assigned meaning.
Distinguish this tool from Turnstone's **Inspect** pane for the page.

Enter with text selected in Read. Pick the notebook button. The picker
consumes the whole gesture including release. Preserve the selection and
source pane while keyboard focus moves into the inspector. An outline
on the button and a path **Read → Toolbar → Clip → Label** identify the
part. Follow a path segment to edit the whole button or toolbar instead.
Use a side pane on a wide window and a dismissible sheet with a return
to the highlighted part on a narrow one. Neither can pass a click through.

### Read the answer

Show the useful facts first. These are illustrative values for a profile
with one pinned notebook. An owner may return a less specific answer.

| Inspector | What a person sees |
| --- | --- |
| Clip to notebook | Toolbar button · This copy in Read |
| Click | Save the current selection to Field notes |
| Hold | Choose a notebook for this clip |
| Source | Selected passage in the reading pane |
| Appearance | Rounded · 14 px label · inherited from the toolbar |
| Used here | Toolbar and a personal reading pane · show both |
| Actions | Customize · Inspect toolbar · Done |

If the selection is gone, show **Select a passage to clip**. If access
is unavailable, withhold the destination name and any identifying counts.
Keep the control inspectable when disabled. Put technical details under
**Details**. A developer can trace the placement and part, the operation
`knot:clip-to-notebook`, provider, missing requirements and winning style.
Allow Inspect to explain a protected command even when Customize is limited.

### Inspect a relationship

Start at either end. In Turnstone, inspect **Tides** on Map and open
**Connections**. In Knot, follow **Provenance** on a note in **Field
notes**. Both arrive at the same connection. These example
labels illustrate Graphshell's `2026-12-19_pane_workspace_plan.md`
D13, W3a and W4a.

> **Field notes → About** follows **Turnstone → Map → Selected subject**
>
> **Shared** · One subject reference, while connected
>
> **Here** · Knot finds notes that cite that subject
>
> **Actions** · None
>
> **Pause** · **Reveal source** · **Customize**

**Connections** temporarily draws the direction of each published
reading. Start with the chosen object. Expand one hop at a time. Pick a
line, its endpoint or the matching entry in a list. Label an assertion,
a computed result, a field effect and a live input separately. A row
may refer to a clip because the note cites it, appear because of a
filter and glow because of Focus. Let the person follow each explanation
without opening the clip or editing the note. Keep the selected subject
when the inspector takes keyboard focus.

In **Customize**, drag from a published output to a compatible input,
or choose **Connect to…** by keyboard or touch. The chooser groups
permitted destinations by app, window, pane and role. Preview the same
draft in either path. A destination in another window has a named
endpoint and **Reveal**. A source that may not name a recipient leaves
no identifying stub. Escape, capture loss and stale geometry cancel a
drag. Release never invokes the control underneath.

For a new cross-app binding, show **Shared data** before
approval. Name the verified recipient, actual fields, purpose, lifetime
and effect of disconnecting. A reference can disclose reading interests.
Offer a count instead only if the role accepts it and the owner permits
it. Show a placeholder until authorized. The trusted host handles the
decision on Apply. Reject unverified or changed endpoints. If either
side withdraws, clear its effects, including accessible descriptions.
Disconnect stops future readings. It cannot recall what another app
already received.

For a **Review** field, offer **Members → Tray** separately from
**Strength → Gauge** where published. **Membership** can name a boundary
sample. **Motion** needs a measured contribution. A receiver
that accepts references cannot consume a force. An action such as
**Add to notebook** opens a separate binding and authorization path.
Scoped CSS can draw the wire but cannot create or retarget it.

### Follow an influence

Use one inspector for the chain. The row on which inspection began
remains the return point. In a wide view keep the trail beside the
selected step. At narrow widths show the current detail, the previous
step and a list of visited stops. Support both the stack's keyboard
commands and a plain ordered list. A graph overview is an alternate
presentation of the same stops and choices.

**Inputs** follows upstream evidence. **Uses** follows disclosed
consumers. Keep arrows in the original direction of flow. Show the
active branch, the selected observation and one useful detail per
step. For example, **Field notes** used **Pilot**. The separate
**About** input and the citation in **Field research** both contributed.
Expanding the citation leaves the subject branch available. Changing
direction preserves the selected binding. For a join, keep the other
inputs visible as siblings. Going back restores the chosen branch.
Collapse repeated sections and reveal branches on demand. The owner supplies permitted neighbors
and whether more results can be requested.

- **Stay here.** Move through the disclosed steps without opening an
  app or changing the inspected result. A highlight is local and
  temporary. **Reveal** requests an admitted handoff to the actual
  owner. Return restores local focus and scroll when possible. If
  the original control has gone, focus the nearest surviving stop.
- **Evidence.** Distinguish a configured link from an observed input.
  Put the consumed value, revision and evidence status in detail.
  Keep an observation while its reference is valid. Indicate a newer
  sample quietly. Switching to live refreshes valid stops without
  stealing focus or rebasing a draft. Surface a gap where permitted.
  A held reference is not a recording.
- **Customize.** Resolve the editable definition separately from the
  evidence. Open a local draft for a published property, a compatible
  endpoint picker for a wire or a named owner handoff. Keep the path
  and its scroll position. Make the edited instance and scope explicit.
  With no edit offer, leave inspection available. A disabled reason
  must be safe to display.
- **Review.** Compare the proposed outputs with the same sample and
  list affected rows by identity. Group pending operations by owner.
  Show each owner's current result, changes, scope and individual
  Apply or Undo. Acknowledgment, refusal, changed base, disconnected
  owner and pending reconciliation have distinct states. An earlier
  acknowledgment cannot erase a newer draft. Confirmation of protected
  actions stays in the trusted owner surface.
- **Return.** Escape first leaves a transient reveal or preview.
  Preserve an unsaved draft or offer Discard before abandoning it.
  Keep this history separate from browser Back and the undo history.
  Revoke invalid accessible names and pending announcements along
  with the visual content. Keep ordinary focus changes from generating
  an invitation, an invocation or another trace request.

Keep the shared controls small. For **Review → About**, one row can
show the reference and its destination. Selecting it reveals the
accepted delivery and the current binding side by side. **Rebind**
opens the compatible sources for About. If a protected editor must
take over, give it the target and an expiring return handle. Resume
at the same row after checking the returned revision. A canceled
handoff leaves unrelated local drafts alone.

Use Graphshell pane workspace W3b in
`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-19_pane_workspace_plan.md`
for the trail contract. Cambium receives keyed rows and scoped outcomes.
It cannot infer a connection from an arrow, a label or a similar value.

### Inspect a permission

From **Access** in a host with an owner surface, pick a path,
its text equivalent or a cell in the app and device matrix. Use the
same selected path and draft as the owner canvas in Graphshell pane
workspace W4b. Mirror the decisions under Mere reservoir D3 and D4.
A regular Turnstone pane can request a handoff with a focus hint.
Only an authorized owner surface can show the full answer and controls.

**Example inspector**

> **Knot on Desktop → Field research**
>
> Open · First-party default
>
> Background · Allowed on Desktop
>
> Edit · Checked on save
>
> Laptop · Last seen yesterday, access unconfirmed
>
> **Rules** · **Manage…** · **Other paths**

Show the operation, scope and current evidence in words, even when a
line is selected by touch. **Rules** expands one reason at a time.
**Manage…** edits an owner-provided choice. A capability that
can only be inspected says who manages it. Keep **Disconnect wire**,
**Block access to this mere** and **Remove device** distinct. A line
can be moved or hidden without changing authority.

In **Restricted**, the app chooser edits the named list. On a rule,
select **This device** or **All devices**. Bind **This device**
to its displayed name and stable ID. Preview **Changes**, **Unchanged**
and **Pending**. Include lost readers and any
remaining access paths. Give a widening action a specific label such
as **Allow Knot on Desktop**. Use the trusted owner's confirmation UI
and report its response. A missing acknowledgment stays pending.

The host supplies the review target, actual effects, expiry and
confirmation channel. Keep these beyond guest styling, replacement
controls, layout export, CSS and ordinary Undo. Applying an interface
draft cannot confirm access. Cancel on loss of the owner session.
Restore keyboard focus to the selected rule after settlement or to
the nearest safe parent when disclosure ends. Announce changes once
without reading hidden identities into an accessibility tree.

### Customize in place

Open a draft for **This copy**. Show the other supported choices with the
uses each would affect. **Shared definition** updates its followers.
**Detach a copy** creates a separately owned definition. A second choice
identifies where the edit will live. Show only the scopes the owner can
save. A local-only setting remains local when a view is exported.

| Page | Edit | Immediate feedback |
| --- | --- | --- |
| Appearance | Label, type size, theme roles, contour, padding and named parts. Switch to CSS on a published part | Highlight the changed part. Show inherited, requested and used values and the winning declaration. Preview normal, focused, pressed, disabled and unavailable states |
| Layout | Move or duplicate, group or split, change order, fit and overflow. Offer a keyboard destination list | Reserve space in the actual pane. Show where the control goes when space runs out and which other placements change |
| Behavior | Inspect or change click, hold, secondary, wheel and shortcut bindings. Choose among offered subjects | Show the target, effect and any conflict in words. For Clip, change click to **Choose a notebook** while preview remains inert |

Change the label to **Collect**, choose a capsule and move it to the
reading footer if the host offers that slot. Show **Only this copy**.
The command name and the other copy stay unchanged. Switch editors
without losing the draft. During preview, pressing the sample shows its
pressed state or describes the proposed action. It cannot open a chooser,
run a script or send a command.

**Cancel** drops the draft. **Apply** saves the reviewed change and
returns to read-only inspection with **Undo**. **Done** resumes ordinary
use. A subsequent, deliberate activation acquires a fresh offer. Undoing
the customization after clipping restores the button and leaves the
notebook entry intact. Escape exits one layer at a time. Keep a
host-owned way to turn off a faulty customization from the keyboard.

### Use the same inspector elsewhere

- **Graphshell viewer.** Inspect **Focus neighbors**. Explain which
  selection it follows and why it may be disabled. Put a second control
  in an offered toolbar. Rebind only through an admitted command.
  Inspect an afterglow stroke on Map to see its style and follow the
  underlying rule separately when the scene host publishes that part.
- **Settings.** Inspect a search match. Show its source block, the query
  which matched it and the real setting owner. **Add to pane** gives
  the same setting another placement with a separate draft. Layout Undo
  cannot undo a setting change. Hold an active result until both blur
  and settlement, except when disclosure is revoked.
- **A standalone Cambium app.** A zoom percentage or playback clock can
  expose a value and a style with no command. Offer **Show elsewhere**
  only if the app can supply the reading there. A role that cannot be
  changed says why. A local catalog and settings adapter suffice.

## How the stack fits together

| Owner | What it supplies | What it receives |
| --- | --- | --- |
| App or guest owner | Published controls, readings, action metadata, allowed targets, slots, revisions and storage | Validated edit requests or a separate, deliberate invocation |
| Graphshell contracts and hosting | Portable meanings, bindings, subject resolution, admitted offers and lifetime rules. Incipit and Platen can supply a workspace | Requests to resolve uses and to route an operation to its actual owner |
| Hest | Command ID, label, effect class, shortcut and disabled reason. An invocation carries ID, schema ID, argument bytes and effect | A host-created invocation on a live route. Hest supplies vocabulary and carries neither the editor state nor the permission decision |
| Cambium | Inspector, controls, visual and text drafts, key-based composition, styling, focus and accessibility | A disclosed description and explicit outcomes. It never infers a write from an observation |
| Rootstock and renderers | Presented frame, hit route, transform, clip, semantics and cancellation. Scenery supplies final geometry for scene parts | A highlight for that frame and an inert candidate for preview |
| Tabard and the app style adapter | Theme roles, measures, named properties and supported mappings to custom paint | Validated scoped declarations and the requested preview state |

**Two routes for Clip.** The editor asks Turnstone to describe a button
and later to save a placement. It can refer to the command by ID without
constructing an invocation. The real action goes through Turnstone's
notebook operation, Graphshell's authoring host and the destination
owner. The host can keep a one-use offer while the caller retains the
passage and destination. A chooser rechecks the source and target after
the prompt. Show the owner's receipt, including a partial result. Never
infer success from dispatch.

Use the same public contracts for a hosted surface and a local one.
Cambium can consume Hest and Chirograph from the Graphshell contracts
workspace. Keep the Graphshell host, Turnstone action enum, notebook
payloads and profile storage outside the toolkit.

## From a pick to a draft

### Publish and resolve

Use three different identities. A definition can have many placements.
A placement can be mounted again after a redraw. Resolve from the
presented occurrence back to the placement and definition at pick time.

| Proposed record | Fields | Lifetime |
| --- | --- | --- |
| Part description | Publisher, definition key and version, stable local part key, public states, role, parent, property types and bounds, slots and allowed edits | Published contract |
| Placement description | Owner, surface, placement key, definition reference, part overrides, source and binding references | Saved by its owner |
| Pick | Host, surface, frame, component route, placement generation, stable member key, part, visible bounds and semantic target | Current presentation |
| Inspection | Admitted path, permitted source and uses, action descriptions, resolved declarations, reasons, owner revision | Read-only and invalidated on change |
| Edit draft | Target, scope, base revision, draft generation, sparse changes, validation issues and preview generation | One edit session |

In a proposed `cambium::inspection` module, expose **describe**, **preview**
and **submit edit** through an application adapter. Pass only a
description and draft into preview. Keep the invocation path outside this
adapter. Reuse [component routes](../../../crates/cambium/cambium/src/retained_composition.rs)
when present. The Rootstock adapter should accept a pointer hit, focused
semantic target or library selection. Resolve against the same presented
frame used by ordinary input. Validate the surface, owner, route and
placement generations before highlighting, applying or returning focus.

Resolve custom-painted groups with their actual member hit function.
Turnstone's member index identifies a member in one frame. Resolve its
stable face key before saving anything. Reordering the faces must not
change the target of a pending edit. A temporary target can be described
without offering a durable selector. After rebind, re-resolve a surviving
key and request a fresh description. Drop vanished, ambiguous or
withdrawn targets, cancel captures and discard late replies. Restore
focus to the surviving placement or its nearest usable ancestor.

### Resolve style and layout together

Give the host a registration table mapping each public part to allowed
property types, states, measured properties, named theme tokens and any
renderer-specific paint roles. The editor shows only those entries. A
rule over **Label** cannot select content inside the reader, another
placement or a trust prompt. Keep mandatory contrast, target and focus
limits effective and explain any adjustment.

Illustrative CSS scoped to one selected placement. The host supplies
the outer boundary. The part selector is proposed.

```css
[part="label"] {
  font-size: 16px;
  color: var(--tabard-color-text);
}
```

Parse rules and validate selectors, declarations and resolved values.
Reject cross-surface selectors, remote resources, private predicates,
cycles and unsupported mappings. Keep invalid text editable and the
last valid preview on screen. The controls and source editor patch the
same declaration. Show which rule wins. Clear removes a local override
and reveals the current inherited value. Structure, action, shape hit
regions and accessibility names remain typed edits.

Paint-only changes invalidate the affected parts. Remeasure for size,
content or layout changes, including text size and overflow. Publish
the resulting paint, hits and semantic bounds together. For example,
a requested toolbar height of 40 px currently fits at 32 px in
Turnstone. Show both numbers. Keep the preferred size when moving to
an unconstrained slot. Retain the host's effective touch target.

### Validate and commit

- Project the draft over a copy of the accepted composition. Use
  [CompositionTransaction](../../../crates/cambium/cambium/src/composition.rs)
  with the owner's validator for keyed components, moves and regrouping.
  Its `apply` advances the transaction's accepted value. Use a private
  transaction during preview. Give a duplicate a fresh component key.
- Show the change by part, affected uses and owner. Submit once with
  the base revision and draft generation. Keep different owners' saves
  separate. A group requires one definition write or an owner's batch
  operation. A setting uses the
  [revisioned provider](../../../crates/system/surface-api/settings/revisioned.rs)
  and [row session](../../../crates/cambium/cambium/src/setting_row_session.rs).
  An acknowledgement for an earlier edit cannot overwrite a newer draft.
- On conflict, show **Mine**, **Current** and the changed fields. Keep
  the draft for review. An unavailable provider cannot be replaced by a
  namesake. Revocation clears private data immediately. Keep only the
  safe parts of an unfinished draft.
- Record the accepted before and after values and revision for Undo.
  Revalidate on reversal. Reproject live content without restoring
  previous selections, permissions, history, readings or commands.
  Export only admitted definitions and typed references. Leave live
  routes and observed values out of styles, logs and shared arrangements.

## Feature targets and done-conditions

| Target | Done when |
| --- | --- |
| Restraint | Review a toolbar, a canvas, a standalone readout and a protected prompt at compact and large text sizes. Remove redundant captions and decoration. Verify that commands remain identifiable by keyboard, touch and assistive technology, labels can be restored, focus and targets remain clear, and the protected effect stays visible without invoking help |
| Pick and explain | Pointer, touch, keyboard and an assistive action identify the same Clip member. An inspection press, hold and release produce zero invocations. At 100% and 200% scale, hit a wedge, a shared edge, a transparent corner and a covered control. Compare the outline to the actual clip and semantic bounds |
| Trace and connect | Reach the same typed link from a note, Map and the keyboard list. Connect a field's members by drag and by chooser. Abort over Clip. Verify one draft and zero dispatches. Deny a recipient, revoke during preview and replace an endpoint. No hidden counts, stale highlights, accessible labels or inherited grants remain |
| Follow an influence | Follow one disclosed branch in either direction by pointer, touch and keyboard. Switch between compact and wide views. Update a held result, reveal a stop in another window, receive two different owner outcomes, then return. Verify focus, draft isolation and removal of private content after withdrawal |
| Review access | Select a wire and a permission for the same app. Verify separate actions. Compare pointer, keyboard and assistive review across devices. Test a blocked app, offline device, stale preview, hidden owner control, persona switch and grant removal while focused. Only trusted confirmation submits the exact displayed change |
| Compose | Place Clip twice. Edit one label, change its contour and move it while previewing. Cancel and repeat with Apply. Only the intended copy changes. Switch compact and wide layouts, then reopen. Verify command identity, focus, text composition, held input and overflow |
| Style | Edit the label through controls and CSS. Exercise an inherited token, a local override, a narrower host limit, invalid syntax, a missing part, a theme change and reset. Check a custom-painted part with and without a registered mapping |
| Bind | Change click to the chooser. Inspect and preview with zero saves or prompts. Leave the editor, activate once and check one prompt. Replace the source during the prompt and refuse it. With a valid source verify one receipt. Undo the interface change and verify the notebook content survives |
| Recover | Exercise a conflicting owner revision, a failed save, revoked access, a removed provider and a missing original control. Undo cannot reverse a later edit. A protected recovery command remains reachable with broken user CSS |
| Share | Run the same inspector with a local readout, a Graphshell viewer command and Turnstone desktop and web. Show capability differences. Verify native accessibility publication and the web mirror with keyboard, reduced motion and high contrast. Test guest isolation and the host-only reset path |

Use [Mandrake probes](../../../crates/cambium/mandrake/src/probe.rs)
to compare presented geometry, focus and owner events. Include a negative
control that routes a rectangular hit to a transparent corner and one
that dispatches on pointer release during Inspect. Both must fail.
Keep actual assistive technology checks separate from automated tree
checks under [the conformance plan](2026-12-22_conformance_plan.md).

## Findings

**2026-12-31.** The [setting row session](../../../crates/cambium/cambium/src/setting_row_session.rs)
tracks edit generation, acknowledgment and unavailability. Reuse that
discipline for each editable trail entry. A setting's local status
cannot establish another owner's result.

**2026-12-31.** [CommandItem::new](../../../crates/cambium/cambium/src/command_surface.rs)
initializes the ID from the label. Use the explicit ID supplied through
`with_id` when shortening, translating or omitting a painted label.
Preserve the accessible name and test identity across presentation changes.

**2026-12-31.** Graphshell's
`graphshell/host/crates/views/mere-view/src/access_panel.rs` distinguishes
an empty list from unavailable evidence and takes human-readable rows.
`graphshell/host/ports/mere-resident/src/resident_status.rs` accepts a
panel focus and returns an acknowledgment. Preserve that narrow handoff.
The inspector requires structured owner data for an editable path.

**2026-12-30.** [CommandItem](../../../crates/cambium/cambium/src/command_surface.rs)
adapts a Hest command with its label, ID, shortcut and disabled reason.
It does not retain every effect or provider detail. Read those from
the live owner. See `graphshell/crates/hest/src/menu/mod.rs`,
`graphshell/crates/hest/src/invocation.rs`,
`graphshell/host/crates/script/authoring-host/src/command.rs` and
`turnstone/src/app/notebook.rs`. The graph viewer already adapts Hest
in `turnstone/ports/graphshell/src/viewer_commands.rs`.

**2026-12-30.** [Presented input](../../../crates/cambium/cambium-rootstock/src/owned_layout/presented_input.rs)
captures layout and style planes and scroll offsets. A standard
[shaped button](../../../crates/cambium/cambium/src/controls/shaped_button.rs)
has a rectangular interactive element underneath its drawn appearance.
`turnstone/src/chrome_view/personal.rs` and `turnstone/src/controls/geometry.rs`
resolve custom regions separately. Inspect must follow the producer's
actual hit contract in both cases.

**2026-12-30.** [Control tokens](../technical_architecture/control-tokens.md)
already yield [setting rows](../../../crates/cambium/cambium/src/control_token_settings.rs)
with application scope and local movement. `turnstone/src/controls.rs`
separates placements and group definitions. Its placement holds a source,
title and annotation. A durable part style needs an explicit override
or a separately owned copy. Reuse the draft and preview controls in
`turnstone/src/settings_pane/buttons.rs` and
`turnstone/src/settings_pane/button_appearance.rs`, the guarded setting
route in `turnstone/src/settings_pane/row_commands.rs` and the browser
adapter in `turnstone/ports/graphshell/src/web_tree/personal/dispatch.rs`.
The shared inspector must preserve their actual availability differences.

## Progress

- **2026-12-31.** Added the influence trail, accessible return behavior
  and review by owner under Graphshell pane workspace W3b. Design only.
- **2026-12-31.** Recorded D1 as a stack design principle. Revised the
  inspector examples and added checks for compact and accessible use.
- **2026-12-31.** Specified the permission inspector, owner handoff,
  scoped preview and accessible outcome. Implementation remains open.
- **2026-12-30.** Added the relationship walkthrough, accessible picker
  and cross-app disclosure and cancellation checks under pane workspace D13.
- **2026-12-30.** Mapped the shared editor to Cambium, Graphshell, Hest
  and Turnstone. Documented the proposed user interaction, contracts,
  limits and acceptance checks. Runtime implementation remains open.
