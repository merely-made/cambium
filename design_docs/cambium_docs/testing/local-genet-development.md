# Local Genet development

**Revised 2026-12-14** for the standalone Cambium workspace and for the branch-tracked, lock-free build rule (D139).
The Mere-rooted redirect procedure and the dated 2026-09 adoption records
moved to the
[receipts file](../../archive_docs/receipts/local-genet-development_receipts.md).

## Current state

Cambium's manifests name the Genet seam crates through `Cargo.toml`'s
`[workspace.dependencies]`. Every Genet row is `genet.git` at
`branch = "main"`. There is no pinned revision and no tracked `Cargo.lock`
(D139, 2026-11-12, `Code/AGENTS.md`), and scripts and hooks omit `--locked`. An
ordinary build therefore takes whatever Genet has pushed to `main`. A local
redirect is needed only for Genet changes that are not pushed yet.

Turnstone's standalone Graphshell web host
(`turnstone/ports/graphshell/web/Cargo.toml`) is a separate workspace that
names Genet and Netrender on its own rows. Check it when a Genet seam change
reaches the web host.

The Roboto face the removed `genet_web_smoke` example used is at
`testing/assets/fonts/Roboto-Regular.ttf`.

## Redirecting to a local Genet checkout

The repository tracks the public main branches. For a private checkout,
pass a machine-local Cargo configuration with `--config`. Keep it outside
the repository and use it only for the local comparison. Verify the build
again without the override before publishing.

## Related gap

Rootstock does not place retained leaf fragments. The finding, first recorded
here on 2026-09-16, now lives in the
[architecture doc](../technical_architecture/2026-09-03_cambium_architecture.md#surface-and-fragment-lifetime).
