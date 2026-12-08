# M.9.1–M.9.10 — conservative resource management

Base f57f181e5cb3e94c1eebe29994b2b0e4f9855d55. Native peer processes remain authoritative; no dirty session is killed, suspended, evicted or automatically saved for memory optimization.

| Phase | Initial scope |
|---|---|
| M9.1 | Existing lazy launch verified before first workspace |
| M9.2 | Preserve attached session and all-peer resize contract; skip unchanged geometry |
| M9.3 | Cooperative wrapper repaint request 40ms visible, 160ms hidden, 250ms hidden in low-resource mode; native repaint/logic not suppressed |
| M9.4 | Once-per-second Linux per-process RSS and actual startup-to-ready latency observations |
| M9.5 | Hidden session remains alive; no implicit process teardown |
| M9.6 | Skip already-applied, paused and non-live link polling before filesystem probes |
| M9.7 | Active native tab metadata parse cache only, exact record+workspace identity; no asset-byte cache |
| M9.8 | Adaptive host polling and skip unchanged observation record writes; no eager engine startup |
| M9.9 | Explicit low-resource mode in private resource fixture, bounded idle cadence; urgent/startup/split/commands fast |
| M9.10 | Required lazy startup and real native policy/session preservation gates; prior regression gates intact |

The peer example wrapper changes require rebuilding seven engine artifacts; original ArtCraft code and lockfiles remain untouched. No measured CPU/RAM reduction or FPS claim; requested polling intervals are not measured frame rates, and original engines can request faster rendering. Resource samples are point-in-time RSS (shared pages may be counted multiple times), not PSS, GPU memory, peak memory or device benchmarks. No production process manager, GPU throttling, memory-pressure eviction, generic asset caching, native power policy, or low-end hardware certification. The explicit low-resource toggle is fixture-only; production migration and all prior blockers remain. New CI required.

## Follow-up — preserve hidden native geometry

Run 48028768057 / job 147372989399: all eight native builds, both Shell CI workflows and source inventory passed. Native menu preflight stopped at the unchanged R12 resize assertion, after resizing the host to 1120x760 with Photo active and Film hidden. The new M9 visible-only geometry update contradicted the established requirement that all attached native child windows and slots resize together. Restore unconditional changed-geometry synchronization for all attached peers, retaining the existing skip for identical geometry. The hidden-resize optimization is withdrawn; cooperative repaint scheduling, polling, link optimization and resource observations remain. No test, timeout, peer wrapper, engine source or lockfile changes in this fix. New full CI is required; M9 resource acceptance was not reached in the failed run.
