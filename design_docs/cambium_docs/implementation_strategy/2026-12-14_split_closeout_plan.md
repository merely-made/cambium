# Cambium split closeout

**Status: implementation complete; shim removal deferred, 2026-12-14.** Follow-up to
graphshell/design_docs/archive_docs/2026-12-14/2026-12-13_cambium_split_plan.md.

## Done-conditions

- **Ownership.** Both repositories check their own side of the dependency
  boundary at commit time, including path aliases. The checks work without a
  sibling checkout. The four desktop probes run from this repository and live
  references point to their owners.
- **Surface contract.** Current clients use `surface-api` directly. Keep the
  forwarding package until consumer changes have landed and fresh resolution
  is clear. Older pinned revisions retain their package.
- **Workshop.** Pelt opens its shared editor, authors and applies a theme,
  then restores it in another process. Exercise the application windows
  using temporary stores and preserve the existing appearance assertions.

## Findings

- 2026-12-14: `scripts/check_port_boundaries.py` checks the resolved toolkit
  graph. Graphshell has separate contract and host workspaces. Tests must
  distinguish their roots even though both contain a directory named `crates`.
- 2026-12-14: The binary is in Turnstone's `ports/pelt`. The browser and
  editor integration is in this repository's `ports/pelt/desktop`.

## Progress

- 2026-12-14: Rechecked published consumers and reproduced the stalled editor
  handoff with the production application.

- 2026-12-14: Both `port-boundaries` hooks run on every commit. Cambium
  checks resolved Graphshell paths. Graphshell separately checks that its
  contracts import neither the host nor Cambium. For a contract change, add
  the new API, migrate toolkit and host, then remove the old API. A simultaneous
  breaking change cannot be published safely across those two workspaces.
- 2026-12-14: The four desktop window scripts live in Cambium. Linux runs
  require an explicit `-Target`; see the [desktop checks](../../../README.md#desktop-window-checks).
- 2026-12-14: Unattributed Classic quality observations from Pelt's browser
  draws blocked Workshop's native frame. Chrome and visible tiles now use
  checked rasterization. Browser redraw waits for the editor's frame lease
  to end. Native save, apply and second-process reopen passed without
  extending the deadline.
- 2026-12-14 (Mark, refines the publish plan): Turnstone, Distillery, Knot
  and Woodshed (including Hocket and Redshank) use `surface-api` directly.
  Keep `mere-surface-api` until the Turnstone and Graphshell synthesis branches
  absorb their main changes. Before retiring it, check all current imports,
  workspace dependencies and patch tables, then resolve consumers afresh.
  A branch tracking Cambium main is not protected by an older local lock.
