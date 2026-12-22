# Cambium

Cambium is a reactive Rust GUI toolkit for native and web applications over
Genet. Meristem reconciles views, Cambium lowers them into a document, and
Rootstock shares layout, painting and input between desktop and browser hosts.

## Using the toolkit

Choose packages by name. The directory names of the desktop, web and
accessibility adapters differ from their Cargo package names.

```toml
[dependencies]
cambium = { git = "https://github.com/merely-made/cambium.git", branch = "main" }
cambium-desktop = { git = "https://github.com/merely-made/cambium.git", branch = "main" }
```

Use `cambium-web` for the browser adapter. Enable `cambium/frozen-table`
only when using the frozen projection-table realization. See the
[core guide](crates/cambium/README.md), [component catalog](design_docs/cambium_docs/technical_architecture/component-catalog.md)
and [package map](design_docs/cambium_docs/technical_architecture/cambium-family-catalog.md).

## Workspace

- [Toolkit](crates/cambium/): controls, reactive core, document integration,
  adapters, accessibility and workbench.
- [Tabard](crates/system/tabard/) and [Workshop](ports/tabard/workshop/):
  themes, measures and embedded appearance editing.
- [Uxtree](crates/forme/uxtree/), [surface contracts](crates/system/surface-api/),
  the `mere-surface-api` re-export, [Pelt](ports/pelt/core/) and
  the [embedding probe](testing/cambium-embed/).

Scene contracts, drafts and layout come from
[Scenograph](https://github.com/merely-made/scenograph). `projection-editor`
wraps its drafts with undo and saving, on `backstep` and `workbench`. Graphshell
supplies only the contracts in its root workspace. Incipit, Cartography, the application
views and the resident belong to Graphshell's host workspace. Building
Cambium does not require a sibling checkout.

## Local checks

From the repository root, with the stable Rust toolchain and Python 3.11 or newer:

```sh
python3 -B scripts/test_check_port_boundaries.py
python3 scripts/check_port_boundaries.py
cargo check -p cambium --lib
cargo check -p cambium --lib --features frozen-table
cargo test --workspace --lib
cargo check -p cambium -p cambium-web --lib --target wasm32-unknown-unknown
```

The `port-boundaries` pre-commit hook runs on every commit, including
manifest-only changes. Run it explicitly with `prek run port-boundaries --all-files`.
The boundary check uses Cargo's all-feature resolution. Graphshell packages
must resolve under its top-level `crates/`, even through path aliases or when
the package omits its repository. Library crates cannot depend on ports.
The toolkit in `crates/cambium/` cannot require the document stack at runtime.

Install the wasm target with `rustup target add wasm32-unknown-unknown`.
The family tracks Git branches. Locks are local; `house resolved show <commit>`
reads the dependency resolution recorded in Git notes. See the
[design index](design_docs/DOC_README.md) for the architecture and design system.

## Desktop window checks

Run these PowerShell scripts from this checkout. Each exercises
`cambium-desktop`'s `smoke` example and writes local evidence to
`Code/testing/cambium/` by default. Set `-Out` to a new directory to override.

- `./scripts/windows-maximized-receipt.ps1` checks restored and maximized geometry.
- `./scripts/windows-snap-receipt.ps1` brings the window forward, moves the
  pointer and captures the full desktop. Run it only in an attended session.
- `./scripts/wayland-frame-receipt.ps1 -Target HOST` checks both frame policies.
- `./scripts/x11-shadow-receipt.ps1 -Target HOST` checks the live XWayland
  window's frame extents under GNOME.

The last two need an explicit SSH destination with an active desktop, a clean
Cambium checkout there, and Genet's `scripts/remote-receipt.ps1` locally
(default: sibling checkout). Use `-RemoteReceipt`, `-RemotePath` and
`-RemoteCargoTargetDir` for other layouts.

## Source and licenses

History was filtered from Graphshell through
[`4b92e20b`](https://github.com/merely-made/graphshell/commit/4b92e20bc7cbe9a9f84aa61ce5ad7aacf3c70d03).
The old `host/` paths remain in that history. The workspace includes the
separately licensed, non-member [dialog fork](support/patches/light-file-dialog/).
See [MPL-2.0](LICENSE) and [notices and exceptions](LICENSES.md).
