# Phase 2C.2 — Native engine runtime (A–I)

Baseline: merged Bridge foundation 637f561a2b8a9aaf4924e33782a63e0a5ec6af77. The two native wire round trips and all seven checks passed in PR #10.

| Scope | Implementation |
| --- | --- |
| A | Dependency-free Mosaic-owned child-process supervisor, separate native build graphs |
| B | Real Photo/Film worker executables built as temporary Cargo examples in existing locked workspaces, reuse verified adapter code |
| C | Private inherited stdin/stdout, bounded outer packets containing existing Bridge wire frames; host-only grant control |
| D | Explicit spawn, discovery, clean shutdown that refuses live documents, forced termination |
| E | Magic/version/engine/incarnation handshake and adapter contract version check; reply request/session correlation |
| F | Dedicated I/O thread, per-exchange deadline including writes, exit detection and kill/reap on transport failure |
| G | Distinct runtime incarnations, stale document rejection, explicit reopen of saved native files; no automatic recovery of unsaved edits |
| H | Single CI runner launches real Photo and Film worker PIDs simultaneously, mutates and saves both, terminates one, verifies other still responds, explicitly reopens saved files |
| I | Existing root CI, source pin checks, bounded framing and stalled-worker tests, actual dual-process smoke (pending) |

Workers are not uploaded as artifacts or published. The build script stages Mosaic-owned code temporarily within the original engine crate, builds with its own lockfile, removes temporary sources and targets, and verifies tracked imported files unchanged. Builds are sequential to limit disk consumption; execution is simultaneous. Original upstream dependency revisions and tests stay intact.

## Scope and limitations

The runtime is synchronous at the host call boundary, not yet a GUI-thread-safe asynchronous scheduler. Trusted host selects absolute executables and paths; inherited pipes bind the direct child, not a sandbox or defense against malicious executables. Stdout is reserved for protocol; unexpected native stdout causes transport failure rather than being ignored. The protocol carries raw native path grants only over private control messages; no race-proof file authorization. Session identifiers are process-local, not authentication or durable IDs; no automatic retries. Termination loses unsaved state. A child process is killed/reaped, not its entire descendant process tree; resource limits and process-group isolation remain to be engineered. Warm restart is explicit from saved files only. No Windows/macOS verification, five other bindings, multi-document support, packaged application, shared GPU, memory savings, native GUI embedding or Live Linking is claimed. Branding/license/security distribution gates remain open.

Run on Linux after baseline prerequisites: build both workers into an owner-only temp directory with scripts/build-native-worker.sh, then run mosaic-core example runtime_smoke with both absolute executable paths and scratch directory. CI results pending.
