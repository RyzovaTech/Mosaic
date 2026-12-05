# R.13.1–R.13.2 native lifecycle remediation

Stacked on PR #25 exact 9f72f683dde7e1e476c78f0676f7eff569942622 to preserve mouse and fresh-process reopen tests. PR #24 still has its full native run in progress, PR #25 is draft; neither is represented as merged.

## Changes
- Shared Attempts state machine tracks a per-workspace generation and Starting/Ready/Closed/Lost transitions. Stale or duplicate transitions fail. A process exit is not a saved document.
- The private Rust composition host creates a fresh directory/profile for each launch (first attempt retains existing fixture path, subsequent attempts use the generation suffix). The driver reads the current directory record rather than trusting old exit acknowledgments.
- Failed launch and observed unexpected child exit leave a visible failed tab. Dead surface metadata is abandoned, not marked clean; other peers stay alive. Retry is explicit and starts a new fixture, not recovered user content.
- Removed two-live-peer cap, one live peer per workspace. Added actual seven-concurrent-workspace test on the same private X11 host. Existing sequential seven-editor, Photo/Film commands, visible menus and fresh-process reopen gates remain required.
- New private lifecycle test closes/reopens Vector, injects a process loss, verifies Photo state survives, retries Vector using a fresh generation, opens all seven original editors together, switches and closes each through original fixture lifecycle.
- No original editor source, manifests, locks or default executable changed.

## Boundaries
Private fixture host remains guarded by its existing flags. Deliberate child termination is a CI-only fault injection, not a user-facing shutdown strategy. This handles observed process loss and launch failures; X11 races, malformed protocol records, startup timeouts and transport/device failures still need robust typed error handling. No production autosave/recovery, arbitrary user-file admission, document path grants, durable document registry, complete original chrome delegation, clipboard/IME or non-X11 backend. No automatic session restoration or permission to release. Seven-concurrent resource viability must be measured by CI before making claims. Do not switch default-run to the fixture executable. Preserve upstream attribution and resolve branding/source distribution rights before release.

## Next product gates
Separate fixture orchestration from production transport, replace private records with bounded typed authenticated local IPC and generation-checked snapshots, admit actual user-selected documents in the same authoritative UI session, implement transactional save/close and durable document IDs, then explicit restore and recovery. Original title/menu commands, platform focus/accessibility, and GPU/portable backend need separate proof. No user-file production launch until those gates are met.
