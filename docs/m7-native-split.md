# M.7.1–M.7.10 — initial native split and connections

Base f28e61ab1fac66b7b4c20b30f5c51312699964fd. Native X11 slots are resized and mapped side by side or stacked, with a host-owned draggable divider and explicit pane focus controls. No duplicate native document, top-level editor window, WebView, or original ArtCraft change.

| Phase | Initial scope |
|---|---|
| M7.1 | Typed distinct-pair split state and bounded physical geometry |
| M7.2 | Two simultaneously visible attached native editors |
| M7.3 | Side-by-side and stacked layouts |
| M7.4 | Draggable divider, 25–75% share and minimum pane dimensions |
| M7.5 | Independent selection of ready open peers; tab outside pair returns to single |
| M7.6 | Single keyboard/command owner; OS native pointer routing, explicit pane header focus and observed native X11 focus |
| M7.7 | Existing Photo→Film relink while Film is focused in a visible split |
| M7.8 | Ready-peer suggestions with qualified-link tooltip; viewing does not create a link |
| M7.9 | Single view without closing peer, small-window fallback and close/loss removal |
| M7.10 | Required actual X11 topology, nonoverlap, child resize, native keyboard/pointer isolation and split-link-return markers |

Private link fixture only, not production default host. Geometry supports all distinct pairs, but runtime qualification targets Photo and Film only. No split of two documents within one engine; no automatic click-to-focus guarantee for original editor child windows: explicit pane controls and observation of actual X11 focus transitions are provided. No forwarding/broadcast of keyboard events. Link update remains gated on active Film pane, explicit source publication and native clean/ack checks. Shelf and Navigator temporarily hide split editors. Existing production M2–M6 blockers remain, including native dialog/clipboard/IME, project reopening, persistent policy, all-engine linking and import. No dependencies or original sources changed. Full accelerated native CI required before merge.
