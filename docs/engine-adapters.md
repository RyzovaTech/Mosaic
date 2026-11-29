# Phase 2B.5 — native adapter boundary (A–I)

Base: Phase 2B.4 merge `a9eedff44cd2fa84fea0a84f1ad2f8b05800c641`. The preceding selected suites recorded 27,394 passed, 0 failed, 90 ignored and 3,469 filtered tests; filtered reasons not fully investigated. This is not full GUI or feature certification.

## A–C: observed API and ownership map

| Engine | Source entry point | Native owner/command boundary | Preview candidate |
| --- | --- | --- | --- |
| Photo | engine/src/facade.rs, engine-core/src/session/documents.rs | Session installs all command tables; documents and active index; native DocId can be remapped on open; command_specs/find; execute | photocraft_io::export PNG (original engine export) |
| Vector | engine/src/lib.rs, session.rs | Session owns multiple DocState; command_specs/find_command and execute with JSON | vector renderer; binding not implemented |
| Film | engine/src/lib.rs | Session owns one Arc<Project>, state/active sequence and revision; command_specs/find_command; execute JSON by value | render_program CPU frame |
| Effects | engine/src/lib.rs, session.rs, preview.rs | Session and command_specs/find_command; project/composition-specific lifecycle | preview/render module; binding not implemented |
| Light | engine/src/lib.rs | Session owns catalog/photo selection; active PhotoId; execute with borrowed JSON; command_specs/find_command | RenderJob/SourceLevel; catalog is not a generic single file |
| Design | engine/src/lib.rs | Session owns multiple DocState, uid/revision and is_dirty; execute borrowed JSON; command_specs/find_command | compose/render; binding not implemented |
| PDF | engine/src/lib.rs, session/files.rs, session/save.rs, commands.rs | Session with DocId; typed create_blank/save_bytes/check_save/mark_saved; COMMANDS/command/is_enabled catalogue, not assumed identical execute API | native render configuration; binding not implemented |

Paths are relative to each imported apps/<engine>/crates directory. Registry discovery is not authorization to execute arbitrary commands. Inspect full native command parameter schemas before exposing additional features.

## D–G: implemented contract

`crates/mosaic-core/src/adapter.rs` is a dependency-free, experimental, transport-neutral Rust interface. Per-instance generation tokens reject stale or foreign local handles; no native pointers or tab indexes cross it. It defines capability discovery, explicit create/open/save-new/close, dirty guard, bounded preview payload, errors and a limited command allowlist. Preview encodings are explicitly distinct; no claim of common color-management semantics. One document per proof adapter is a deliberate limitation, not the final project or catalog model. Save-new accepts explicit trusted host paths and refuses observed existing targets; it is not a race-proof filesystem sandbox or a general overwrite policy. Do not expose proof paths or raw error strings to untrusted IPC. Production broker, async jobs, cancellations, revisions, resource budgets, protocol version negotiation, durable project IDs, multiple documents and color management belong to subsequent work.

## H–I: actual engine proofs

Mosaic-owned sources under adapters/photocraft and adapters/filmcraft implement the same contract using real native Sessions. Photo: create, layer/fill, native .pcraft save/open, decoded preview pixels and layer persistence; Film: native project/sequence, marker edit, .fcproj save/open, CPU preview, marker persistence. Both assert dirty-close refusal, existing destination refusal and stale token rejection. Proofs run as temporary integration test files in the original locked engine workspaces (original manifests and lockfiles unchanged); cleanup and tracked source diff check follow success. Contract unit tests run in shell CI as well. No new engine dependencies are added to the root workspace. These are engineering proofs, not production adapters or UI embedding.

Run: `bash scripts/adapter-proof.sh photocraft` or `filmcraft` after installing baseline prerequisites. CI results pending. Do not merge until both native proofs and source/shell checks pass. The remaining five native bindings are not implemented, and no Bridge/IPC or GUI wiring is claimed. Public-source branding and distribution gates remain open; no license or visibility changes made.
