# Phase 2A — independent source environments

Mosaic owns the shell, tabs, future bridge, asset routing and Live Linking. The seven original Craft projects remain independent source trees. This is a source-composition milestone, not an engine build or runtime integration.

## Pinned sources

| Path | Upstream | Git commit |
| --- | --- | --- |
| `apps/photocraft` | [storytold/photocraft](https://github.com/storytold/photocraft) | `7199576a936087c52b0febe1b884885e163462e9` |
| `apps/vectorcraft` | [storytold/vectorcraft](https://github.com/storytold/vectorcraft) | `c6e0514cbe0f8494d6fdf71024718f78a0b2d9ba` |
| `apps/filmcraft` | [storytold/filmcraft](https://github.com/storytold/filmcraft) | `8df7ab5ee6212abc56ac80dff235e3b6443cbd57` |
| `apps/effectcraft` | [storytold/effectcraft](https://github.com/storytold/effectcraft) | `98ea1248ceee0f15dcfedfe10255aa3e41c997ff` |
| `apps/lightcraft` | [storytold/lightcraft](https://github.com/storytold/lightcraft) | `2d62488dd26687ed61320e53ebb97332939cdbc3` |
| `apps/designcraft` | [storytold/designcraft](https://github.com/storytold/designcraft) | `a3c3f6856799308503425b608a501dd045a3f4e4` |
| `apps/pdfcraft` | [storytold/pdfcraft](https://github.com/storytold/pdfcraft) | `ec8703ab893317d90548ec3a1fff796eb8c2c877` |

These were the default-branch commits retrieved on 2026-11-29. Each pinned Cargo manifest declares Rust 1.95 and MIT OR Apache-2.0. Each root tree contains LICENSE-MIT, LICENSE-APACHE and NOTICE. The submodules preserve the entire upstream tree unchanged, including licenses, asset attribution, AGENTS.md and build configuration. The exact upstream dependencies, assets, trademark terms and distribution obligations still require a comprehensive audit before packaging or redistribution.

## Working with independent checkouts

```sh
git submodule update --init
python3 scripts/verify_upstream.py
cargo test -p mosaic-core
# Phase 2B only: build an individual engine in its own directory
# cd apps/photocraft && cargo check --workspace
```

The root Cargo workspace excludes every upstream app. Do not flatten the workspaces, unify their Cargo.lock files, or rewrite shared dependency versions merely to make a combined build compile. Each engine may have its own toolchain and patches. Submodule paths are source boundaries, not process or security isolation. No upstream runtime or executable is invoked by Mosaic yet.

When engine changes are necessary, create a dedicated fork or submit an upstream patch, then update the corresponding Git URL and reviewed commit in a dedicated PR. Never commit dirty upstream working directories or blindly track latest. Do not remove original notices. ArtCraft logos and branding are not granted by the code licenses; do not distribute an independent modified product with restricted branding. Mosaic's own code license remains undecided.

## Verification gate

The separate source-inventory CI initializes the seven pinned repositories and checks their exact Gitlink commits, expected URLs, manifests, license files, clean tracked working trees and exclusion from the root Cargo workspace. It does not execute upstream build scripts or certify dependencies, editing behavior, licensing compliance or performance. Existing shell CI remains unchanged. Phase 2B must independently verify actual engine builds.
