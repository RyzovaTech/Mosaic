# M.4.1–M.4.10 — Live Linking initial native integration

Base 2673e5c899faa8356675123d695e427a84ac996b. Reconciles the actual Photo-to-Film native adapter logic from PR #29 (6ff2819fdf80e3bc43963a1f487c8dd06aee05fb) with M2 safe save adapters and M3 main. Does not merge the outdated PR or reuse its failed clipboard gate as evidence.

| Milestone | Initial scope |
|---|---|
| M4.1 | Single-flight graph coordinator, acknowledgment and unknown-state block |
| M4.2 | Explicit seven-engine directed compatibility matrix; only Photo PNG → Film candidate admitted |
| M4.3 | Native Photo PNG export and Film import/place/checked relink/render/save/reopen |
| M4.4 | Committed publication revision detection; automatic update on active destination, not background raw edit monitoring |
| M4.5 | Dependency frontier, exact ticket and preflight, no speculative target revision |
| M4.6 | Private chrome global ON/OFF, retain links |
| M4.7 | Individual link pause/resume, keep pending revision |
| M4.8 | Freeze last applied revision and remove link metadata, retain native files |
| M4.9 | Missing-source detection/resume, dirty target refusal, unknown completion blocks replay |
| M4.10 | Required two-revision native pixel comparison, timeline identity, save/reopen and control tests; previous seven-engine gates retained |

Private fixed fixture only. No production file picker, actual M3 package integration, arbitrary native paths, full all-seven cross-engine capability, automatic dirty-edit publication, persisted global/per-link policy, production context menu, complete independent asset relocation, crash recovery or real user-file application guarantee. Snapshot/independent controls are metadata-only and retain the fixed immutable asset; they do not copy/rebase media into a different folder. Unknown completion deliberately blocks further mutation; no automated recovery. Native adapter failure after mutation can cause private peer exit; no rollback claim. Missing source checks stable trusted fixture file, not integrity hash. Production must bind native generations and content identities to tickets and persist policies. PR29 clipboard failure is an outstanding M2 blocker and not included as a passing test. Original source and lockfiles unchanged. CI workflow renamed Mosaic full native integration; no regression gate removed.
