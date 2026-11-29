# Phase 2B.2 — review findings and release gates

Review of PR #5 original head `4681dfdc733878ad45303a184a1ec7d5ce6ee8d0` against merged Phase 2B.1. No imported engine, lockfile, dependency selection or upstream attribution modified.

## A–I status

| Scope | Evidence / disposition |
| --- | --- |
| A — engineering governance | Reviewed applicable governance, engineering, AI verification, security, privacy, product, research and IP guidance. No authority to select a license or publish. |
| B — workspaces | Seven independent root Cargo manifests inspected: all declare MIT OR Apache-2.0 and Rust 1.95; original per-engine patches and lockfiles retained. |
| C — dependencies | Independently recounted all seven locks: 6,402 entries, 1,403 distinct registry tuples. Static review script emits full locked package records and tracked Cargo manifest declarations, including target/build/dev dependencies. Default resolved metadata leaves 82 unmatched lock entries; direct declarations are not runtime reachability. |
| D — Git sources | 22 source IDs, 21 resolved repository/commit pairs across 8 repositories. Existing root declaration evidence retained; constituent package and asset review still needed. |
| E — overlap | 425 identical registry tuples across all seven; 1,063 shared by at least two; 1,049 distinct registry names, 275 with multiple versions. Shared tuples do not prove compatible features, ABI, forked UI types or resource ownership. Keep independent builds. |
| F — licenses | All seven root source declarations verified. License metadata collection succeeds; full license texts, exception/obligation analysis, unmatched packages and distribution SBOM remain outstanding. |
| G — assets | All seven brand licenses and app-icon licenses inspected; path inventory and notice-based findings below. Asset-by-asset redistribution clearance not established. |
| H — offline | Feasibility plan only. External Git/registry sources, catalogs, optional fonts/models and system inputs remain; no offline-build claim. |
| I — strategy | Recommend evaluating MIT OR Apache-2.0 for Mosaic-owned code only, subject to owner and legal review. Do not relicense third-party work or publish until distribution gates pass. |

## Verified CI evidence for original head

[Run 46234194615](https://github.com/RyzovaTech/Mosaic/actions/runs/46234194615): static lock inventory and all seven metadata jobs passed. All seven license evidence artifacts were listed, not opened or individually adjudicated.

| Engine | Resolved package manifests | Unmatched locked entries |
| --- | ---: | ---: |
| PhotoCraft | 1013 | 5 |
| VectorCraft | 946 | 0 |
| FilmCraft | 847 | 76 |
| EffectCraft | 922 | 0 |
| LightCraft | 812 | 1 |
| DesignCraft | 803 | 0 |
| PdfCraft | 977 | 0 |
| Total | 6320 | 82 |

No automated missing-license/missing-declared-file flags in these reports. This narrow check is not a permissive-license policy, SPDX validation, advisory scan or license-text review. Unmatched entries must be investigated with exact source IDs, feature and target matrices; do not assume all are optional.

## Asset review

Non-truncated Git trees for each imported engine were inspected. Extension-based counts are candidates, not a comprehensive asset list.

| Engine | Tracked files | Font candidates | Media candidates | Binary/model candidates |
| --- | ---: | ---: | ---: | ---: |
| PhotoCraft | 3530 | 4 | 99 | 1 |
| VectorCraft | 3413 | 9 | 392 | 0 |
| FilmCraft | 1348 | 7 | 71 | 0 |
| EffectCraft | 1745 | 8 | 37 | 0 |
| LightCraft | 1475 | 3 | 44 | 0 |
| DesignCraft | 938 | 13 | 40 | 0 |
| PdfCraft | 1924 | 5 | 135 | 0 |

All seven `docs/brand/LICENSE-brand.txt` files explicitly exclude the ArtCraft marks from the source license and require removal/replacement when publishing or distributing modified/derived work. Do not publish the repository, documentation, installers or binaries bearing those marks; verify source and packaged branding, including embedded assets, before release. Preserve lawful plain-text attribution. All seven `assets/app-icon/LICENSE.txt` files separately declare the original individual Craft app artwork MIT OR Apache-2.0; do not conflate those icon licenses with ArtCraft trademarks. Mosaic should have its own visual identity.

Observed notices include:
- PhotoCraft: OFL fonts; Lucide/Feather ISC/MIT; SCOWL word list; BSD-3-Clause libfacedetection weights (`crates/algo/data/libfacedetection.bin`); externally sourced translations.
- VectorCraft: OFL fonts, Lucide/Feather icons, embedded egui fonts under their own terms.
- FilmCraft: OFL fonts, optional craft-fonts, public-domain/CC0 showcase media claims in upstream NOTICE.
- EffectCraft: OFL fonts and additional egui fonts, optional PDF parser; inspect SAM2 notice and any downloaded models separately.
- LightCraft: OFL fonts; public-domain showcase photo claims; rawtoaces-data Apache-2.0 and CIE data CC-BY-4.0 attribution obligations.
- DesignCraft: OFL fonts; public-domain/CC0 English hyphenation and MIT Spanish patterns; PDF-backend notices.
- PdfCraft: OFL fonts, ISC/MIT icons and CC0 highlighter; Foxit/PDFium fonts and Adobe CMaps BSD-3-Clause; ICU4X Unicode-3.0 data; optional craft-fonts, translations and vendored code notices.

Source references: each engine's root NOTICE, docs/brand/LICENSE-brand.txt and assets/app-icon/LICENSE.txt; review referenced ATTRIBUTION.md, ASSETS.md, assets/ATTRIBUTION.md and other license texts before distribution. Claims in upstream notices are declarations, not independent authorship verification. The inventory does not cover untracked downloads, runtime assets or all file formats. Use artifact-specific review.

## Offline and release gates

1. Inventory non-Cargo inputs and exact hashes: system packages, translation catalogs, optional fonts, models, codec/native libraries and build scripts.
2. Resolve the 82 unmatched entries and review every relevant license expression, exception, notice, patent/codec issue and dependency advisory for target artifacts. Include the Mosaic shell dependencies.
3. Experiment with pinned per-engine Cargo vendoring/source replacement in disposable checkouts; do not replace older Git Craft revisions with newer imported sources without compatibility evidence. Retain notices and provenance.
4. Verify clean, network-disabled builds with a provisioned toolchain/system inputs and independent targets. Run original tests, then real runtime workflows. No claim of offline support until this succeeds.
5. Before any public repository or binary distribution, remove/relicense restricted marks, assemble artifact-specific third-party notices and SBOM, obtain owner license decision and appropriate review. No release or visibility changes authorized here.

The static review script writes a full lockfile, manifest-declaration and asset-path evidence artifact for review. It is not a license classifier. Engineering can continue in private after audit evidence is accepted; unresolved distribution gates remain tracked and cannot be treated as passed.
