# Phase 2B.4 — independent native functionality

Baseline: Phase 2B.3 merge `bf738a8b0991ad1ab4bf25d5a4adbfb5264b5b8f`. Seven default Linux native desktop binaries and selected engine library tests passed previously; root Mosaic shell lock and Rust 1.88.0/1.100.0 checks passed. This phase increases functional evidence before adapter design.

## Selected upstream suites

| Engine | Original crate suites (directory names) | Intended evidence |
| --- | --- | --- |
| PhotoCraft | engine, engine-core, engine-paint, engine-vector | Layer commands, selection, history, paint, export and native document handling; facade alone is insufficient |
| VectorCraft | engine, render, format | Geometry/command regressions, rendering and document persistence |
| FilmCraft | engine, render, export, format, golden | Timeline/media commands, export, project fixtures, committed reference-image comparisons |
| EffectCraft | engine, render | Animation/keyframes, compositing, import/export and renderer checks |
| LightCraft | engine, raw, develop, pipeline | RAW processing, color/develop operations, catalog/preview/export |
| DesignCraft | engine, render, format | Layout, page operations, save/read and PDF-related engine regressions |
| PdfCraft | engine, render, organize, edit | Document/page operations, annotations/forms, editing/rendering and export |

The selection is based on the imported crate layout and original engine integration test modules. Exact package names are discovered from manifests, checked against each independent Cargo workspace. Run all default-feature library and integration targets for these selected packages, with their existing assertions and fixture handling. No custom pass criteria are substituted for upstream tests. Original ignored tests and internal environment-dependent skips are not claimed as executed. FilmCraft reference images must not be regenerated. No upstream release or publishing workflow is invoked.

## Execution

Seven isolated Linux CI jobs (two concurrent, 120-minute limit), Rust 1.100.0, original committed lockfiles, separate targets, baseline native packages plus ffmpeg and basic fonts. Fetch exact pinned catalogs when present. Store raw test logs even on failure and print test result totals. A successful test command with zero observed passing tests is not accepted. Audit failures from actual logs; do not change source/test tolerances or suppress failures just to get green CI.

Run locally with the prerequisites: `bash scripts/engine-functionality.sh photocraft` (replace name as needed).

## Acceptance and follow-up

- All seven jobs and unchanged-source regression must pass on the actual current PR head before merge.
- Review the counts, ignored tests and known internal skips; inspect exact failures before deciding whether an environment fix or actual engine fix is required.
- This is a selected suite baseline, not full upstream CI parity. No claim of all-feature builds, real hardware GPU parity, GUI interaction, native window embedding, complete format coverage, model downloads or production readiness.
- Follow with targeted fixture-driven creative workflows and controlled GUI/runtime smoke tests where necessary. Phase 2B.5 adapter design must distinguish verified native document operations from unsupported capabilities.
- Public-source branding and distribution rights, security/asset/license review, and cold offline builds remain unresolved. No visibility changes, licensing decisions, distribution or imported engine modifications are authorized here.

Current phase status: test harness committed; execution evidence pending.
