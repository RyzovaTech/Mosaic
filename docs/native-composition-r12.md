# R.12.1 — Native composition architecture research candidate

Baseline 90687e710ed6f440c3842eed09036fc9d32d9fec; PR #20 merged after 13/13 checks, all seven independent original frontend jobs and aggregate gate. This is an experimental Linux/X11 backend, not a release or approval of an embedded standalone-window UX. The product constraint remains one native Mosaic application, no external launcher, no duplicated editor implementation, no screenshot proxy, no standalone child application chrome.

## Decision under test

Preserve each editor's pinned Rust dependency graph and renderer. Photo egui 932a73b and winit f8b490f; Film egui f502528 and winit a517b384. Observed original eframe CreationContext exposes raw-window-handle and native options support hidden roots; both pinned winit forks re-export raw-window-handle 0.6. Their X11 extension supports an embed-parent attribute but pinned eframe viewport builders do not expose a parent attribute. Candidate therefore creates an initially unmapped rendering peer and explicitly verifies/reparents its native X11 drawable to a host-owned slot before letting original App initialization or any UI paint proceed. The peer executables are private custom original-UI adapters, not launches of the original standalone binaries. No screenshot capture, pixel streaming, web technology, manifest edits or dependency convergence.

This is technically child-window composition at the operating-system level. It must not be mistaken for the requested final native-content architecture. The sole visible top-level test window is a tiny X11 host with real tabs; original editors draw directly to live child surfaces. Original editor internal chrome remains unmodified. If visual or behavioral integration feels like a wrapper, or platform constraints cannot be met, reject this candidate for production. No permanent backend decision or portability claim.

Alternatives: (1) native child surfaces (this narrow experiment), useful for isolating fork and renderer ownership but platform-specific, IME/accessibility/dialog/drag/tear-off risks; (2) original render-to-texture with a versioned compositor IPC, actual GPU buffer sharing or drawing protocol, not desktop screenshots: promising portable content integration but requires audited render hooks, texture/callback lifetimes and synchronization; (3) common-fork in-process component hosting: requires reviewed dependency/ABI migration and original UI regression, not blanket pin changes. Compare with measured evidence before selecting production architecture.

## Evidence required by this candidate

- Independently locked build of original Photo and Film frontend peers under exact upstream pins, with private runtime profiles.
- Private Xvfb display only. Verify each peer is initially unmapped and root-parented, then reparent to a host-owned native slot before original UI initialization. No published binaries, screenshots, or artifacts.
- Verify exactly one viewable top-level window, exact native parent and visible/unviewable states, actual OS keyboard focus, real XTEST tab clicks and original peer raw pointer movement after switching.
- Original Photo and Film session commands edit actual native state, check dirty refusal, preserve Photo exact pixels and Film marker across switches; native save/close/reopen verification and clean shutdown before host teardown.
- Resize both native surfaces and verify geometry. This tests X11 geometry, not DPI or GPU correctness after resize. UI callbacks and native pointer movement do not prove user-driven editing gestures in the cross-fork composition; previous Photo standalone host has the original Layers interaction proof.
- Bounded command sequence over private fixture files only. No production IPC, security sandbox, clipboard broker, native dialogs or accessibility bridge; no public file admission. Normal teardown acknowledges saved fixtures; on test failure terminate isolated synthetic peers and fail the job. No user data or telemetry. Original source, manifests and lockfiles unchanged.

## Acceptance beyond R.12.1

R.12.2 must prove original Photo + Film in the selected actual Mosaic shell, real editing gestures and original chrome delegation. Validate GPU/surface lifetime, focus/IME/clipboard, menus/dialogs/accessibility, DPI/resize, background work, safe close and crash behavior. Native child surface candidate is explicitly Linux/X11 only; Wayland, Windows and macOS need separate design. No screenshot proxy or standalone window wrapper is an accepted product outcome. If this candidate fails, diagnose exact logs and compare render-to-texture or in-process alternatives; do not relax topology or state assertions to green.

Licensing and public source/branding review remain unresolved. No distribution; retain notices and provenance. The prior merged compatibility proofs are not replaced or weakened. CI pending.
