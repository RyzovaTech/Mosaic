# Phase 2D-R.1 — Original frontend reuse audit

Baseline [bafc97f9d9ea26a7d020e1b6d47d710f33b22bc7](https://github.com/RyzovaTech/Mosaic/tree/bafc97f9d9ea26a7d020e1b6d47d710f33b22bc7). Decision: Mosaic's differentiation is cross-engine composition, not reimplementing familiar editing tools. Stop expanding replacement Photo/Vector/Film/etc tool panels until a real original-frontend embedding proof exists. PR #16 remains open and unmerged as an experimental branch; do not discard its history. Preserve merged native bridge, worker, tab and Photo proofs as headless/integration reference, not a feature-parity target.

## Source evidence

All paths below are relative to each imported apps/<engine> tree. Read Cargo.toml, crates/ui-egui/Cargo.toml, crates/ui-egui/src/lib.rs and app.rs, app/frame.rs, apps/<engine>/src/main.rs and NOTICE. See frontend-audit.json for pinned seams and exact fork revisions.

| Engine | Existing app | Host seams and ownership |
| --- | --- | --- |
| photocraft | PhotocraftApp | pub fn logic_frame(; pub fn ui_frame( — Context + Session + Services; eframe Frame, GPU initialization, control drain, dialogs and window commands |
| vectorcraft | VectorcraftApp | pub fn frame_input(; pub fn ui( — Session + Services; native desktop wrapper, window hooks, stylus, input and renderer |
| filmcraft | FilmcraftApp | impl eframe::App for FilmcraftApp; pub fn logic_inner( — Session; native creator, host hooks, audio clock, GPU export, media and job pump |
| effectcraft | EffectcraftApp | pub fn tick( — Session; desktop wrapper, eframe Frame/GPU, playback/audio, job/control queues |
| lightcraft | LightcraftApp | pub fn logic(; pub fn ui( — Session + Services; catalog journal, render tasks, native desktop wrapper, quit guard |
| designcraft | DesignApp | pub fn logic(; pub fn ui( — Session + Services; native wrapper, layout/render jobs, quit and native menus |
| pdfcraft | PdfCraftApp | impl eframe::App for PdfCraftApp; pub fn with_host( — Context/intake or Host + AppServices; Wgpu/Glow fallback, settings, on_exit, document panes |

These are implementation entry points, not evidence of embedding compatibility. Several frontends implement eframe::App directly; Vector, Light and Design expose UI routines and have desktop wrappers. Photo exposes explicit frame methods. Film/Effect own playback and audio; Light owns catalog and journal semantics; PDF supports two render backends. All seven have real original editor frontends, and the earlier standalone build/functionality results are not integrated UI regression evidence.

## Compatibility

Root Mosaic eframe =0.31.1; each original frontend declares egui/eframe 0.37, with immutable fork patches. Four egui revisions (Photo/Vector, Film/PDF, Effect, Light/Design), two winit revisions (Photo differs). All original workspaces edition 2024 and minimum Rust 1.95. Their craft-libs pins also diverge (see existing dependency audit). Cargo patch selection, incompatible Context/Ui/Frame types, native link constraints and GPU callbacks make direct inclusion into the current root graph unproven. Do not silently unify pins or edit imported lockfiles.

## Architecture candidates for 2D-R.2

1. **Preferred first investigation: isolated original frontend surface.** Build a dedicated host example inside Photo's pinned workspace; use original UI routines and same native Session, with a minimal Mosaic-owned navigation region. Prove an actual original panel/canvas gesture edits native state, not a screenshot or a duplicate editor. Determine which window/context/render services must be delegated. This first experiment is not yet a cross-process compositor.
2. **Independent process surface composition:** investigate native child surface or rendered surface transport plus input/focus/IME, accessibility, dialogs, clipboard, GPU synchronization, DPI, resize, crash/quit and platform compatibility. Preserve independent build graphs. A screenshot stream is not a production editing surface; an external-window launcher is not acceptance.
3. **Single-process common fork migration:** only if targeted dependency and native-link compatibility is proven and approved. Higher risk to upstream fidelity and process isolation. No blanket version changes.
4. Rebuilt controls: retain limited existing bridge proof for headless testing and cross-engine orchestration only; not product strategy.

## Integration contract / hard requirements

- One Mosaic-owned application experience: workspace navigation, tab ownership, project and asset registry. Original workspace panels/tools keep their native interaction and rendering logic.
- Exactly one authoritative native Session per open document. Do not run an independent headless worker and UI Session editing the same path; the UI-hosted session must eventually expose the Mosaic bridge or equivalent audited adapter. Preserve handle correlation, dirty/close protection, path ownership and crash semantics. No automatic retry of mutations.
- Separate host actions (focus, close, native dialogs, clipboard, file grants, title, shortcuts, menu and persistence) from editor actions. Namespace settings and caches; no writes to installed upstream app profiles by default. No external control listeners, auto-update or network hooks enabled for a proof. Verify offline behavior rather than claiming all upstream network paths disabled.
- GPU textures/callbacks and event-loop ownership require explicit proof. Preserve native render correctness and undo/history; avoid serializing internal Rust pointers/types across forks. Bound frame resources and queues; no sandbox claim.
- Phase 2D-R.2 acceptance: architecture decision backed by a compiled original-UI Photo proof using its own locked dependencies, one host window, one session, native edit + save/reopen pixel verification, clean shutdown/dirty refusal, and no fake pane. Test original frontend-specific behavior, not just eframe startup. If a seam requires edits to imported code, stop for reviewed provenance and explicit patch policy; do not bypass source pin verification.
- Later proof with a second different fork must demonstrate real workspace switching inside one Mosaic experience before committing to seven-engine composition. Measure costs and verify input focus, modal routing, rendering and failure isolation.

## Product value roadmap

2D-R.1 static audit; 2D-R.2 compatibility/surface proof; 2D-R.3 original Photo workspace integration; 2D-R.4 second fork and remaining workspaces gated individually; 2D-R.5 shared navigation and host UX (not reskinning editors); 2D-R.6 original frontend regression. Phase 3 Live Linking: typed asset identities, revision-aware links, dependency graph, cycle rejection, snapshot/live modes, invalidation and export correctness. Universal project and asset registry: local durable identifiers and provenance, portability, explicit ownership. Performance: measure lazy activation, memory/GPU use and recovery. No artificial parity claims or timeline promises.

## Rights and distribution gate

All seven NOTICE files declare MIT OR Apache-2.0 for code and explicitly exclude ArtCraft marks. Photo's brand license separately restricts use in modified/derived distribution; retain legal notices, review all seven exact brand licenses and third-party assets/dependencies before distribution, remove/replace restricted branding as required or obtain permission. Existing public source imports already contain restricted brand assets; this is an unresolved source-publication review, not merely a future binary-release issue. Owner must promptly assess rights/visibility and appropriate remediation. No visibility changes, destructive history edits, brand asset copies, or distribution in this audit. Do not imply endorsement. This is engineering evidence, not legal clearance.

## Verification

Static audit verifier checks manifest pins, frontend package names, app structs, lifecycle seam markers, desktop launcher entry and notice/license presence. It does not compile frontends or validate legal rights. Existing source inventory and shell CI remain intact. Audit changes only documentation, verifier and its CI; no editor code, original source or locks changed. No embedding or feature integration is claimed complete. CI pending.
