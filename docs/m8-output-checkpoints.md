# M.8.1–M.8.10 — initial saved Output Center and checkpoints

Base 806d84318e121a3a7148d1a9216c0714fa4e731f. The private native host exposes saved-output readiness and copy-only checkpoint actions. Original editor sources and dependencies unchanged.

| Phase | Initial scope |
|---|---|
| M8.1 | Typed output readiness and bounded checkpoint history |
| M8.2 | Reuse actual native Photo PNG and Film committed preview PNG; no new render adapters |
| M8.3 | Host-owned Output Center, native focus isolation |
| M8.4 | Package availability and acknowledged output checks |
| M8.5 | Stale live graph, missing file and unknown native outcome block linked output |
| M8.6 | Complete saved payload + graph checkpoint copies |
| M8.7 | Session-local numbered history, project scoped, max 16 |
| M8.8 | Restore to new package, no overwrite or running-session rebind |
| M8.9 | Portable saved project copy |
| M8.10 | Actual native PNG bytes/pixels, stale-output refusal, two checkpoint copies, missing asset refusal and copy restoration gates |

Only trusted synthetic fixture paths are admitted. Saved PNG publication uses existing no-clobber durable publication; signature is not a full decoder, native acceptance verifies actual PNG bytes/pixels. Linked output is the previously acknowledged committed Film frame, never current unsaved contents or video. Current package output requires no open editors. History is session-local, does not scan disk, and is not a persistent revision database. Package copy validates identity/availability/size but has no cryptographic payload integrity manifest; it assumes stable trusted source directories and does not defend against concurrent malicious replacement. Interrupted copy may leave incomplete directories; no blind retry or overwrite. Restore copies saved metadata and bytes only, not native document reopening, unsaved recovery, or rollback in place. No arbitrary destination dialogs, generic export adapters, all-seven format support, production file admission, complete Light catalog migration or default host migration. All previous regression gates retained; new gates need remote CI.
