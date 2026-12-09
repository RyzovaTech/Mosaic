# Mosaic

Seven creative engines. One creative space. Experimental, desktop-first workspace by Ryzova, with gratitude to the independent ArtCraft creators.

**Status:** verified experimental Linux/X11 native integration fixtures, not a shipping creative editor. Seven exact original source trees are vendored; all seven original native editor surfaces have been exercised in a private test host. The default `cargo run -p mosaic` application is still the earlier shell prototype, not the verified native integration host. Do not use either for real work. No public installer or production release is declared.

## What has been verified

- Native workspace/document foundation and original editor lifecycle, using synthetic fixtures.
- Saved Universal Project package, Photo-to-Film Live Linking, Link Navigator and project Shelf/Command Palette.
- Photo/Film native split layout, saved PNG outputs, copy-only checkpoints, resource policy and dirty-state retention.
- Accelerated eight-artifact CI with full native regression gates.

See [internal native preview staging](docs/m13-native-installation.md), [release architecture](docs/m10-release-architecture.md) and [independent QA handoff](docs/m10-independent-qa.md). These features are private integration evidence, not a claim of all-engine production support. Real file dialogs, clipboard/IME, production host migration, broader linking/export/import, persistent recovery and platform installers remain work in progress.

## Source checkout and developer verification

    git clone https://github.com/RyzovaTech/Mosaic.git
    cd Mosaic
    python3 scripts/verify_upstream.py
    cargo test --locked --workspace
    cargo check --locked --workspace --all-targets

The root Cargo workspace excludes the seven independent vendored workspaces. No submodule initialization is needed. Native dependencies and external pinned dependencies are still required; see CI configuration and [accelerated native CI](docs/accelerated-native-ci.md). The full Linux native fixture gate is `scripts/prove-unified-native-batch.sh`; use the documented CI prerequisites and isolated synthetic environment, never real files.

## Layout

- `crates/mosaic-core`: workspace, project, linking, output and resource models.
- `apps/mosaic`: earlier default shell and separate private native-composition binary.
- `apps/{photocraft,vectorcraft,filmcraft,effectcraft,lightcraft,designcraft,pdfcraft}`: exact independent upstream source trees.
- `integration/native-composition`: private native fixture adapters and acceptance driver.
- [Current machine-readable upstream pins](docs/upstream-pins.json) and [original source provenance](docs/upstream-sources.md).

## Attribution and licensing

Mosaic is an independent project, not an official ArtCraft product or partnership. Original upstream projects: https://github.com/storytold and https://github.com/storytold/craft-libs. Original source projects declare MIT OR Apache-2.0; preserve all exact original licenses, notices and attribution. Code licensing does not automatically grant brand, logo or asset rights. Mosaic-owned contributions are licensed under [Apache-2.0](LICENSE); see [NOTICE](NOTICE). Original engine code and third-party material retain their original terms. [Legal review](docs/m11-licensing-attribution.md) records unresolved distribution rights, including separately restricted ArtCraft marks already present in the public source repository. No public distribution clearance is claimed. 
