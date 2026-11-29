# Phase 2B.2 — dependency and license evidence

Baseline: merged Phase 2B.1 commit `38a29c09436e9d05fc35f68cc209f589f7f10ec8`. All seven independent native builds and selected engine library tests passed on PR #4 head `40d2675f63d8bea78aa1827e9cb14fe50f597891` in [run 46221494404](https://github.com/RyzovaTech/Mosaic/actions/runs/46221494404). This audit changes no upstream code, lockfile, feature or build setting.

## Observed lockfile inventory

| Engine | Package entries | Registry | Git | Local/path |
| --- | ---: | ---: | ---: | ---: |
| PhotoCraft | 1018 | 879 | 109 | 30 |
| VectorCraft | 946 | 813 | 101 | 32 |
| FilmCraft | 923 | 817 | 71 | 35 |
| EffectCraft | 922 | 789 | 98 | 35 |
| LightCraft | 813 | 733 | 47 | 33 |
| DesignCraft | 803 | 710 | 72 | 21 |
| PdfCraft | 977 | 831 | 103 | 43 |
| Total entries | 6402 | 5572 | 601 | 229 |

Counts repeat packages across seven separate locks; they are not unique dependencies or binary footprint. 1,403 distinct registry name/version/source tuples, 22 exact Git source IDs, 21 normalized repository/resolved-commit pairs across 8 repositories. Every registry entry has a 64-hex checksum; this is metadata presence, not a fresh downloaded checksum verification. Root Mosaic shell dependencies are outside this seven-engine inventory.

## Git root manifest declarations checked at all 21 resolved commits

| Repository | Resolved revisions | Declaration |
| --- | ---: | --- |
| [craft-libs](https://github.com/storytold/craft-libs) | 8 | MIT OR Apache-2.0 |
| [egui](https://github.com/storytold/egui) | 4 | MIT OR Apache-2.0 |
| [winit](https://github.com/storytold/winit) | 2 | Apache-2.0 |
| [winprint.rs](https://github.com/storytold/winprint.rs) | 3 | BSD-3-Clause |
| [craft-ai-integrations](https://github.com/storytold/craft-ai-integrations) | 1 | MIT OR Apache-2.0 |
| [vectorcraft](https://github.com/storytold/vectorcraft) | 1 | MIT OR Apache-2.0 |
| [filmcraft](https://github.com/storytold/filmcraft) | 1 | MIT OR Apache-2.0 |
| [indd-utils](https://github.com/storytold/indd-utils) | 1 | MIT OR Apache-2.0 |

Exact source IDs/counts: [dependency-lock-inventory.json](dependency-lock-inventory.json). Exact commit links and root Cargo.toml declarations: [git-license-evidence.json](git-license-evidence.json). These are manifest declarations, not proof that every constituent package or asset has the same terms.

## Integration hazards and choices

- craft-libs spans eight resolved revisions. egui spans four; winit two; winprint.rs three. Do not unify these by search-and-replace. egui type identity and patch selection need deliberate compatibility tests.
- Several engines depend on an older VectorCraft Git commit; EffectCraft also depends on an older FilmCraft Git commit. These are not the imported current trees. Replacing the dependency with the vendored application path without proving API/format equivalence is unsafe.
- PhotoCraft has two distinct craft-libs source IDs pointing at the same resolved commit: requested 3eb5b528b08211844bc5c95c5a4fd169894d52ff and af4e8181e69dd26d6f3537b881dd78ec466d374d, both resolved to af4e8181e69dd26d6f3537b881dd78ec466d374d. Record the discrepancy rather than altering the successful lockfile.
- Keep separate workspaces and pin-specific dependencies. For future offline/source-independence work, first consider isolated per-revision dependency source vendoring, verify license and tree provenance, then test cargo's source replacement or targeted path patches one engine at a time. Do not claim offline builds yet.
- Initial Bridge research should avoid exposing fork-specific UI types across engine boundaries. A versioned protocol and independent worker proof can preserve current builds. Actual embedded GUI architecture is still a decision, not implemented.

## License evidence and remaining gates

The workflow collects Cargo metadata in each locked workspace without compiling; its artifacts list package license expressions, declared license file presence and unmatched lock entries. A successful collection run is not license approval. Review every flagged entry, every unmatched optional/target-specific package, actual license text, notice requirements, fonts, artwork, codecs/patents, translation catalogs (PhotoCraft/PdfCraft), OS packages, model assets and other non-Cargo resources. Registry crate advisories/security review is separate. Do not run third-party release or publishing scripts.

The current baseline does not include every optional feature or platform, and metadata is not a distribution SBOM. Generate an artifact-specific inventory and legal review before distribution. Mosaic's own license decision remains with the maintainer. Preserve upstream notices and remove restricted branding for independent distribution as applicable. No authorization to publish binaries or make this private repo public is implied.

Run `python3 scripts/audit_engine_dependencies.py` for the offline inventory check. The dedicated branch audit workflow runs separate metadata collection jobs and preserves reports for 14 days. This milestone records the audit foundation; full package/asset review remains open until evidence is collected and assessed.
