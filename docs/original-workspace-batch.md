# Phase 2D-R.4–R.11 — Original frontend compatibility batch (pre-integration)

Stacked on R.3 PR #19 exact head 0fd2dfe6c3e15158b9103ff9fc59ac2d13813100; R.3 native CI was still running when the batch started. This work does not merge unchecked code, discard the previous Vector PR, or replace the original tools.

## Implemented batch

- R.4 Photo: retain the native original-panel and document-tab harness, add a shared surface-generation/focus lifecycle registry to its host. This is an integration foundation, not completion of original Photo production file services or removal of upstream window chrome.
- R.5 Vector: stage original VectorcraftApp under its pinned desktop package, delegate raw/tick/UI, actual rectangle and native save/close/reopen with serialized PNG comparison.
- R.6 Film: original FilmcraftApp, timeline project and sequence, native marker persistence and original exit hook.
- R.7 Effects: original EffectcraftApp, composition/solid, native save and reopen, native frame shutdown.
- R.8 Light: original LightcraftApp and isolated catalog open, persist/flush/reopen/close, renderer shutdown. Empty catalog fixture only, no RAW/image editing proof.
- R.9 Design: original DesignApp and native text-frame creation, save/close/reopen; no claim of full original desktop exit wrapper.
- R.10 PDF: original PdfCraftApp and actual blank PDF opened using public app open_bytes, JavaScript disabled, startup update check disabled, native rotate/save/reopen, verify page rotation, close and exit.
- R.11 compatibility verification: shared toolkit-neutral surface generation, focus and bounded extent/frame sequence metadata tests; independent matrix across all seven locked workspaces, gate requires all seven jobs. No cross-fork texture transport or real multiple editors in one window yet.

All six new hosts use a common native navigation/focus contract and call the original frontend UI routines directly in a private eframe window, including Home/editor switching in a controlled fixture. These are separate build/test executables, not the product architecture or a launcher. The test mutations are native commands against the UI-owned Session, not actual pointer gestures; the previous Photo harness does test an original panel click and native document-tab clicks. A completed UI callback is not proof that every native panel displayed correctly. No production user files, no publishing artifacts, no imported code or lockfile edits. Temporary examples removed on exit. Runtime profiles isolated, no claim of network sandboxing. Original native UI services and cleanup vary; actual CI logs determine correctness.

## Remaining R.4–R.11 acceptance gates

One Mosaic-owned native window with no embedded standalone window chrome, no external app launch, no screenshot proxy. Decide actual compositor/host toolkit migration with evidence, not just version matching. Before declaring integration, demonstrate two original frontends with DIFFERENT fork pins switching in the same native window, including real interactive input, DPI/resize, clipboard, IME/focus, dialogs, accessibility and GPU ownership. One authoritative native session per editor/document, real file service, dirty/busy close refusal and acknowledged shutdown, no original float/tear-off escape unless deliberately supported. Then integrate each engine and verify actual feature regression; separate proof jobs alone do not satisfy this gate. The SurfaceRegistry is metadata only, not a renderer, resource budget, IPC authorization, or GPU transport. Home logic pause in controlled fixture is not a production playback/autosave policy. Original source branding and third-party rights/public publication review remain unresolved. No release or redistribution authorization. CI pending.

Product direction: original UI components and engines, unified native navigation, Universal Projects, Shared Assets and Live Linking. No feature rebuilding.
