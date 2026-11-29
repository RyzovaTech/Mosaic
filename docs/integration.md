# Integration boundary

Phase 1 is a shell, not an engine merge. Phase 2A.1 replaces the seven Gitlinks under `apps/` with exact upstream source trees in Mosaic history, preserving their own workspaces, build configuration, licenses and source layouts. Upstream commit and tree provenance is recorded; upstream commit history is not imported. See [source inventory](upstream-sources.md). Each workspace owns native engine document state when an adapter is added. The shell owns navigation, session metadata and view routing only. Do not replace native documents with a lowest-common-denominator model.

## Observed upstream constraint

The default-branch Cargo manifests inspected on 2026-11-29 declare Rust 1.95 and use differing `craft-libs` Git revisions:

| Project | Example revision |
| --- | --- |
| PhotoCraft | `af4e8181e69dd26d6f3537b881dd78ec466d374d` |
| FilmCraft | `a4db799563c9ccd7217e1731ec34c58f6ba57248` |
| VectorCraft | `610c86792a02aa3d416926ee44e3ec3788dea853` |

FilmCraft additionally pins its project-format crate separately. PhotoCraft's manifest documents a matching egui fork patch requirement. These are observed manifest references, not a complete dependency audit or immutable pins for the engine repositories. Inspect all seven actual cloned commits before choosing an integration strategy.

## Proposed adapter contract (not implemented)

An adapter should expose engine identity/version, explicit load/shutdown, native document create/open/save/close, dirty-state check, command availability, contextual tool panels, and a bounded preview/export interface. Native file formats and editing state stay inside their engines. Shell IDs are session-local in this starter; durable project-scoped IDs and revision identifiers must be designed before Live Linking.

Evaluate a compatible common Craft revision plus embedded views versus isolated engine workers. Cargo patch rules, type identity across egui versions, GPU ownership and third-party terms must be checked first. A separate worker may be a useful alternative if dependency compatibility cannot be established; process isolation requires IPC and measured rendering overhead. Do not assume loading all seven engines together will work or use less RAM.

## Gates

- P1: build, core tests, manual tab navigation and platform smoke test; no active tool pretends to edit a file.
- P2A/2A.1: vendor seven exact pinned source environments and verify tree identity, license-file presence and workspace separation.
- P2B: independently build and test each pinned upstream engine with its own toolchain/dependency graph; record failures and resource requirements.
- P2C: design a versioned Mosaic Bridge protocol.
- P2D: connect Photo and Film native documents in one shell; preserve edit/save round trips. Verify dirty document close and engine error handling. Extend to other engines only after the adapter boundary works.
- P3: implement typed asset references, revision events, dependency cycle rejection, stale preview invalidation, explicit snapshot versus live mode, and export correctness. Demonstrate Photo edit -> Film preview update without manual export/import. No silent flattening or source mutation.
- P4: measure startup, per-engine memory, GPU use and latency; implement resource budgets based on measurements.

No cloud service, shared account, commercial workflow or engine dependency upgrade is mandated by Phase 1.
