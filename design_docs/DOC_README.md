# Cambium design docs: index

## Working principles

Read this index and [the documentation policy](DOC_POLICY.md) before making changes.
Graphshell dependencies belong to its contract workspace only. Keep host-specific
views in Graphshell. The source transition is recorded in
graphshell/design_docs/archive_docs/2026-12-14/2026-12-13_cambium_split_plan.md.

Use the presented input route for interface inspection. Keep inspection
and preview separate from activation. Hosts own edits and permissions.
Use the [stack design principle](cambium_docs/implementation_strategy/2026-12-30_inspect_customize_plan.md#design-principle-for-the-stack)
for everyday controls, optional detail and decisions that must stay visible.

## Cambium family

- [Inspect → Customize](cambium_docs/implementation_strategy/2026-12-30_inspect_customize_plan.md) is a **plan, 2026-12-31** for the shared picker and editor, published parts, CSS, layout, behavior and guarded changes in Turnstone and standalone hosts.

- Scenograph engine boundary (2026-12-19): `scenograph/design_docs/scenograph_docs/implementation_strategy/2026-12-19_scenograph_engine_plan.md`. The [toolkit architecture](cambium_docs/technical_architecture/2026-09-03_cambium_architecture.md) describes how Cambium hosts it.

- [Touch, scroll, and scrollbar input stack](cambium_docs/implementation_strategy/2026-12-23_touch_and_scroll_stack_plan.md): **in progress, 2026-12-23**: shared Rootstock touch-pan/inertia, non-passive cursor-synced web wheel, painted/interactive overlay scrollbars (D1–D3), and keyboard container scrolling across `cambium-web` and `cambium-desktop`.

- [Paper fallback](cambium_docs/implementation_strategy/2026-12-10_paper_fallback_plan.md): **complete, 2026-12-15**: Turnstone 7001a15c uses Tabard paper and ink for unstyled web pages and standalone text, with independent Reader colours, Workshop preview and Pandect persistence. Genet 4bc64ceef33 supplies the page defaults.

- [Split closeout](cambium_docs/implementation_strategy/2026-12-14_split_closeout_plan.md): dependency gates, desktop probes, surface clients and Pelt Workshop.

- [Mere in desktop title bars](cambium_docs/implementation_strategy/2026-12-05_mere_title_bar_plan.md) records the focused-pane, local browsing and owner-only access rulings.

- [conformance_plan](cambium_docs/implementation_strategy/2026-12-22_conformance_plan.md): **in progress, 2026-12-29**: CF1 to CF12 built. Fixed-position controls, scrolling in both directions, native and web checks, the application survey and Turnstone's settings are tracked in CF4, CF7, CF8 and CF13.
- [incremental_relayout_adoption_plan](cambium_docs/implementation_strategy/2026-10-17_incremental_relayout_adoption_plan.md): **in progress, 2026-12-24**: P0, P1 and P3 landed; a change lays out only the boxes it reaches, and an inserted or removed row restyles only what it affects; P4 is partly open; other later work is in the table projection plan.
- [cambium_presentation_plan](cambium_docs/implementation_strategy/2026-10-28_cambium_presentation_plan.md): **in progress, revised 2026-12-28**: [Gemini Pelt](cambium_docs/implementation_strategy/2026-10-28_cambium_presentation_plan.md#q6-gemini-pelt), second browser viewport V1, unsupported borders drawn solid (D5), browser tenants, UA widgets, portable tiles, operator presence; holds the open items of the archived composition and raster retention plans.
- [app_composition_brief](cambium_docs/research/2026-10-06_app_composition_brief.md): **research, ruled AC1 to AC12; status revised 2026-12-08**: E1b owed, AC11 and AC12 unbuilt, AC10 probe unrun.
- [raster_retention_follow_ons](cambium_docs/implementation_strategy/2026-12-06_raster_retention_follow_ons.md): **plan, 2026-12-06; nothing built**; shared query data, GPU attribution and wing receiving, cut from the archived raster retention plan.
- [Cambium family catalog](cambium_docs/technical_architecture/cambium-family-catalog.md): workspace members, compatibility names, feature gates and contract dependencies.
- [cambium_architecture](cambium_docs/technical_architecture/2026-09-03_cambium_architecture.md): ownership rule, where the family lives and its package names, surface and fragment lifetime, external viewport producers, scroll planes and requests, the Mandrake scenario lane; revised 2026-12-08.
- [Shared device recovery owner](cambium_docs/technical_architecture/2026-10-11_shared_device_recovery_owner.md): ADR, one recovery owner and a detachment barrier for a shared render device; receipt paths not found 2026-12-08.
- [control-tokens](cambium_docs/technical_architecture/control-tokens.md): **first slice landed 2026-12-10**: `--cambium-<control>-<part>` tokens for the shell, title bar and workspace sheets, the build check, Tabard measures, and what is not covered yet.
- [component-catalog](cambium_docs/technical_architecture/component-catalog.md): coverage rule and covered contracts for the executable component catalog, run locally from the workspace root.
- [genet-compatibility](cambium_docs/technical_architecture/genet-compatibility.md): current Genet boundary (branch-tracked, untracked lock), Cambium package and version table, text-field, accessible-name, scroll-bound and custom-leaf contracts, direction rule; revised 2026-12-08.
- [graph-canvas-swatch](cambium_docs/technical_architecture/graph-canvas-swatch.md): the bounded `GraphCanvas` swatch contract, its variants and fields.
- [namespace-claims](cambium_docs/technical_architecture/namespace-claims.md): crates.io names claimed 2026-07 and the later published names.
- [upstream-xilem](cambium_docs/technical_architecture/upstream-xilem.md): Xilem provenance and patch ledger for Meristem and the xilem_web-derived Cambium files.
- [local-genet-development](cambium_docs/testing/local-genet-development.md): testing unpushed Genet changes under branch-tracked builds; rules for a local redirect; the local override procedure is open.
