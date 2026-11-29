# Mosaic — Phase 2A source foundation

Seven creative engines. One creative space. Experimental, desktop-first workspace.

**Status:** standalone shell with seven pinned upstream source submodules; no ArtCraft engines integrated into the UI. Phase 1 Linux CI passed; manual GUI and other platform verification remain pending. This is not a creative editor yet. Upstream source and original assets are retained in their independent checkouts, not bundled in the Mosaic binary. No external service, login or telemetry is included in the shell code.

## Source checkout

Clone with `git clone --recurse-submodules https://github.com/RyzovaTech/Mosaic.git`, or run `git submodule update --init` in an existing checkout. Gitlinks pin the exact upstream commits; never use `--remote` for reproducible builds. See [source inventory](docs/upstream-sources.md). The Mosaic shell can still build without initializing the upstream submodules.

## Run

Install a current stable Rust toolchain and the eframe platform build prerequisites. On Debian/Ubuntu see `.github/workflows/ci.yml` for the native development packages. Then:

```sh
cargo test -p mosaic-core
cargo check --workspace --all-targets
cargo run -p mosaic
```

Commit the generated `Cargo.lock` after a successful dependency resolution. CI currently tests Linux only; Windows/macOS builds and GUI smoke checks remain pending. The app uses standalone eframe 0.31.1 as a replaceable shell prototype, not the upstream Craft fork. The declared Rust version is a provisional minimum for the starter, not a verified MSRV.

## What to try

1. Create two Photo tabs, rename them, switch to Film, create another tab.
2. Return to Photo; its active document should be remembered.
3. Click a Film document in the shared project registry; the owning workspace should open.
4. Close an active tab and verify an adjacent tab is selected. Close all tabs and verify the empty state.
5. Notice that tool controls are intentionally disabled: document tabs contain metadata only, no editable pixels or timeline.

All metadata is session-only. Closing the app loses it. There are no file import/export operations or Live Links in Phase 1. Do not use this build to store real work.

## Layout

- `crates/mosaic-core`: UI-independent workspace/document state with six unit tests.
- `apps/mosaic`: native shell, nested tabs, contextual disabled tool palette and shared document navigation.
- `apps/{photocraft,vectorcraft,filmcraft,effectcraft,lightcraft,designcraft,pdfcraft}`: independent pinned upstream Git submodules.
- `docs/upstream-sources.md`: exact source pins and independent build boundaries.
- `docs/integration.md`: upstream integration boundary and Phase 2 acceptance gates.

## Attribution and licensing

Mosaic is inspired by the independently developed ArtCraft suite. Upstream repositories: https://github.com/storytold and https://github.com/storytold/craft-libs. The seven source projects declare MIT OR Apache-2.0 in their READMEs. Before incorporating code, review the exact pinned license files, third-party asset terms, trademarks and dependency notices. Do not include ArtCraft logos in a modified independent distribution. A license for the new Mosaic code has not been selected by the project owner; this starter deliberately does not add a LICENSE file or purport to relicense upstream code.
