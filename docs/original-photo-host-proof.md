# Phase 2D-R.2 — Original PhotoCraft host compatibility proof

Baseline 8c990493b2bb900295760d09180b9dc2dd935078, PR #17 merged after 6/6 checks and seven source audit markers. This is a separate experiment, not a replacement editor or a product release.

## Architecture decision under test

Use PhotoCraft's original egui fork and native workspace lock. Stage a Mosaic-owned host example temporarily inside the existing desktop package, with a navigation/status header and the original PhotocraftApp in the remaining UI scope. Forward raw input, logic, UI and exit callbacks. Exactly one original app owns the native Session. Do not spawn a second headless worker for this document. Do not link incompatible egui Context/Ui/Frame types into the root Mosaic graph. No existing production shell change, no new dependencies, no permanent imported source edits or lockfile changes.

## Acceptance

1. Compile using the pinned native desktop package and translation revision.
2. Original toolbar and Layers panel present in an eframe harness, with a host control above the panel.
3. Click the actual original Layers panel's Create a new layer control; assert the same native Session gains a layer and is dirty.
4. Click the host close control while dirty; assert refusal. Forward native close guard as well (OS-level close automation not yet tested).
5. Dispatch native fill through PhotocraftApp::run; compare decoded pixels before/after.
6. Fixture-only native save, close and reopen through the same session; verify exact decoded pixel equality and clean state. This is not proof of native UI Save dialog/file service integration.
7. Launch real original frontend in a Mosaic-owned Xvfb window, run multiple UI frames, verify fixture save/reopen, request clean shutdown and observe on_exit. This is distinct from synthetic panel click proof.
8. Require every pass marker, preserve original source pins and audit. No public binary or screenshot artifact.

Private CI profile isolates HOME, XDG config/cache/data/state and temp; original desktop's updater, external control listener, settings store and native file service are not installed by the wrapper. Offline cargo test avoids fetching during runtime; it is not network sandboxing or comprehensive upstream network verification. No claims of full original UX parity, input/IME/accessibility beyond tested panel, host focus/docking/modal routing, real GPU acceleration, external integration, cross-process embedding, or production deployment. Software Vulkan/Xvfb is a Linux experiment. This is not yet embedding in the root egui 0.31 shell; a second fork proof and a unified surface transport/host contract remain required. Original branding and third-party rights/public source publication review remain unresolved; no modified release binary or screenshot is distributed. PR #16 remains preserved unmerged. CI pending.

If original frame layout, UI hooks, dependencies or GPU initialization fail, inspect actual logs and revise the host seam without removing acceptance assertions. Do not silently patch imported source or unify dependencies. Only once evidence is green choose the next integration architecture.
