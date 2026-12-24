# Cambium

Cambium is an experimental reactive Rust GUI toolkit for native and web
applications over [Genet](https://github.com/merely-made/genet). `meristem`
reconciles views, `cambium` lowers them into a document, and
`cambium-rootstock` shares layout, painting, and input across desktop and
browser hosts.

## Using the toolkit

Cargo package names for the host adapters differ from their directory names:

```toml
[dependencies]
cambium = { git = "https://github.com/merely-made/cambium.git", branch = "main" }
cambium-desktop = { git = "https://github.com/merely-made/cambium.git", branch = "main" }
# browser host: cambium-web
```

Enable `cambium/frozen-table` only when using the frozen projection-table
realization. See the [core guide](crates/cambium/README.md),
[component catalog](design_docs/cambium_docs/technical_architecture/component-catalog.md),
and [package map](design_docs/cambium_docs/technical_architecture/cambium-family-catalog.md).

## Workspace

| Area | Packages |
| --- | --- |
| [`crates/cambium/`](crates/cambium/) | `cambium`, `meristem`, `cambium-rootstock`, `cambium-desktop`, `cambium-web`, `cambium-winit`, `cambium-a11y`, `workbench`, `backstep`, `control-tokens`, `mandrake`, `sprigging` |
| [`crates/system/`](crates/system/), [`crates/forme/uxtree/`](crates/forme/uxtree/) | `tabard`, `surface-api`, `mere-surface-api`, `uxtree` |
| [`ports/`](ports/), [`testing/`](testing/) | `tabard-workshop`, `pelt-core`, `pelt-desktop`, `cambium-embed` |

Cambium depends only on [Graphshell](https://github.com/merely-made/graphshell)'s
top-level `crates/` contract root and [Scenograph](https://github.com/merely-made/scenograph)
(whose optional `editor` and `authoring` features take `backstep` and
`workbench` from here).

## Build and check

Requires stable Rust (`wasm32-unknown-unknown` installed) and Python 3.11+:

```sh
python3 -B scripts/test_check_port_boundaries.py
python3 scripts/check_port_boundaries.py
cargo check -p cambium --lib
cargo check -p cambium --lib --features frozen-table
cargo test --workspace --lib
cargo check -p cambium -p cambium-web --lib --target wasm32-unknown-unknown
```

`prek run port-boundaries --all-files` enforces that Graphshell imports resolve
under its contract root, library crates never import `ports/`, and
`crates/cambium/` stays decoupled from the document stack at runtime.
`Cargo.lock` is untracked; inspect recorded resolutions via
`house resolved show <commit>`. Attended desktop geometry scripts
(`scripts/windows-*-receipt.ps1`, `scripts/wayland-frame-receipt.ps1`,
`scripts/x11-shadow-receipt.ps1`) write local captures under
`Code/testing/cambium/`. Architecture docs live in
[`design_docs/DOC_README.md`](design_docs/DOC_README.md).

## License

[MPL-2.0](LICENSE) (see [`LICENSES.md`](LICENSES.md), including the non-member
dialog fork under `support/patches/light-file-dialog/`).

---

*This readme is periodically refreshed with an automated workflow. I edit as needed but take it with a grain of salt!*
