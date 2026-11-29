# Phase 2C.3 — All seven engine bindings (initial implementation)

Baseline 1b464c0386f0e9796bb0722ea32bba730a9a1021: PR #11 verified simultaneous Photo/Film IPC, clean shutdown, timeout and forced termination isolation. This change adds native bindings for the other five engines without adding any engine dependency to Mosaic core or modifying imported source.

| Engine | Native operations | Preview |
| --- | --- | --- |
| Vector | Session file.new, document.open/save, shape.rectangle/ellipse, dirty, close | native PNG serialize at 0.25 scale, bounded returned payload |
| Effects | comp.new, layer.newSolid, file.open/saveAs/closeProject, dirty | native render_rgba8 at max side 256 |
| Light | existing native catalog directory, photo.rate, persist/flush_log, inspect rating, close | unsupported |
| Design | file.new/open/saveAs, frame.create, dirty, close_document | native page renderer, max side 256 |
| PDF | create_blank/open_new/open, typed RotatePages, save_bytes/check_save/mark_saved, dirty, close | native PageRenderer, first page at max side 256, JavaScript disabled |
| Photo / Film | reuse existing verified adapters | existing native preview paths |

LightCraft uses a journaled directory catalog, not a generic SaveAs file. Discovery explicitly excludes Create, SaveNewNative and Preview; the CI-only seed fixture is not a user-facing creation API. Rating changes are flushed to disk; no rollback/discard promise. On a persistence failure report dirty and require a successful explicit catalog.flush before close. Catalog creation, RAW/develop/preview workflow and comprehensive commands remain open. Design and PDF titles are limited to native creation semantics; no shell title persistence promise.

Worker build harness uses the existing independent locked workspaces, stages only temporary example code and deletes it. No native worker binaries uploaded or published. The seven-process smoke is intended to verify distinct simultaneous PIDs, independent request routing, basic native edits, six save/reopen and preview paths, Light catalog rating persistence, forced termination of Photo while six peers remain responsive, stale handles and shutdown. Preview output bounds are not a hard native memory or GPU budget. PNG equivalence is checked at dimensions/nonempty level in this smoke; Photo's earlier decoded-pixel test remains separate. Not full editing/format verification.

## A–I status
A–E initial native code committed, F independent worker harness extended, G–I CI verification pending. Native API compile or runtime failures must be fixed from actual CI logs; do not suppress failing checks or enable fake capabilities. Remaining Light functionality, GUI scheduling/embedding, full resource and process-tree isolation, durable project IDs, recovery of unsaved state, licensing/branding and Windows/macOS remain separate unresolved gates.

## Initial CI correction

Run 46260786239 stopped at VectorCraft with Rust E0599: the pinned `vectorcraft_format::base64_decode` returns `Option<Vec<u8>>`, not `Result`. Map `None` to the adapter's typed InvalidInput via `ok_or`. Photo built before the failure; later five workers were not reached. Keep the same integration acceptance test, but collect independent build outcomes for all seven before failing the job if any build fails. No test or capability is bypassed. The new head still requires CI verification.

## Second CI correction

Run 46265035062 independently built Photo, Vector, Film, Effects, Light and Design successfully. Only the PDF worker example failed with E0432/E0433 because its pinned engine crate has no direct serde_json dependency. Keep the original manifest and lockfile intact. The adapter exposes only a fixed first-page 90-degree rotation and inspection; recognize their exact JSON token sequences with JSON whitespace between tokens and emit numeric-only JSON inspection output. This is deliberately not a general JSON parser: alternate numeric syntax, escaped keys, unknown or duplicate keys and trailing data are refused. The seven-worker test now checks those rejections and valid whitespace before editing. Improve transport/Bridge failure diagnostics without removing any assertions. All-seven runtime smoke was not reached in the failed run and remains pending.
