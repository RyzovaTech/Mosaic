# M.5.1–M.5.10 — initial native interaction slice

Base 31527949e10e340fd074043aac2404875cd169e2. Keep original ArtCraft UI untouched. The private Linux/X11 host adds a compact Links toolbar and a native in-host Navigator page (not a separate window or web overlay). While open, original child surfaces remain attached but hidden and the host owns focus. Escape returns to the original native editor. The matrix reflects real adapter admission; selection alone never creates a connection.

| Scope | Initial implementation |
|---|---|
| M5.1 | UI-independent typed route and connection view; existing coordinator authoritative |
| M5.2 | Links, explicit compatible publish action, global live control and status |
| M5.3 | Seven-by-seven selectable directed matrix |
| M5.4 | Actual right-click on matrix/connection row opens inline connection options; no native editor asset interception |
| M5.5 | Source-based first compatible destination; unsupported cells show explanation only |
| M5.6 | Existing project-wide live toggle preserved |
| M5.7 | Per-link pause/resume, freeze applied revision, independent metadata |
| M5.8 | Text/symbol state derived from acknowledged graph and private failure state |
| M5.9 | Arrow route selection, Escape focus return, text labels; not full accessibility certification |
| M5.10 | Native X11 click/right-click/keyboard/focus/route/status acceptance markers added to existing M4 runtime test; all previous gates retained |

Only fixed Photo PNG -> Film route is implemented; not 42 real adapters. Navigator currently enabled only in explicit synthetic link fixture. No arbitrary user files or actual M3 package connection integration. The initial Link action requires saved fixture destination and edited source. Native source publication remains explicit; no raw-edit monitoring. Snapshot/independent retain existing files and do not rebase assets. Right-click is inside the Mosaic Navigator, not the original editors. Full keyboard accessibility, screen-reader testing, production toolbar/project mode, persistent controls and all M2–M4 blockers remain. No new dependencies or upstream modifications. Optimized CI should rebuild the changed host, while unchanged native peer artifacts may be reused subject to cache scope and environment fingerprints.

## Follow-up — native chooser input synchronization

Run 47980467676, job 147206033312: all eight builds and same-run artifact verification succeeded. The original native chooser preflight passed, but menu preflight timed out at `chooser accepted photocraft`, with Home active, no peer admitted, chooser still visible and X11 focus on the host. This establishes a missed admission, not a Photo compiler/startup failure; exact event-loss cause remains unproven. The repair stabilizes chooser widget IDs and introduces a private frame observation of actual egui pointer position and button state. The driver now requires successive layout frames, actual hover, press and release acknowledgments and the existing native action outcome. No retries, synthetic host commands, skipped tests or relaxed action timeouts. New CI required.
