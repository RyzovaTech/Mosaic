# M.3.1–M.3.10 — Universal Projects, initial integrated batch

Base 80d9e7f50636f21ab2eb2e8224f804b36b05f9e8. Retain the existing UniversalProject v1 graph and its Live Linking metadata. This slice integrates a new immutable directory package with project.mosaic manifest, six native document files, a closed procedural LightCraft catalog snapshot/log, and shared PhotoCraft-exported PNG. No original upstream source or lockfiles changed, no new dependency.

| Milestone | This slice | Release work remaining |
|---|---|---|
| M3.1 | package architecture, explicit project/standalone mode | production ownership coordinator |
| M3.2 | existing v1 manifest inside package | migrations, update/overwrite transactions |
| M3.3 | register acknowledged saved fixtures for all seven | real user document selection, multiple documents and native session binding |
| M3.4 | shared native PNG asset registration and filtering | asset UI, dedup, linked media relocation and import |
| M3.5 | private native Home buttons and project summary | production Home/navigation to real project documents |
| M3.6 | immutable save and manifest reopen | actual all-seven package document reopening, edit/save lifecycle |
| M3.7 | portable directory clone preserving IDs and bytes | arbitrary dependency closure, complete Light catalog originals/settings, archive/export UX |
| M3.8 | missing/unsafe payload detection, clone refusal | content checksums, repair/relink UI and recovery |
| M3.9 | explicit standalone mode, no required project | production application integration |
| M3.10 | core unit tests and required native fixture markers | user-file and platform acceptance |

New package directories are exclusive and private on Unix. Payloads are bounded, copied with exclusive writes, flushed before manifest publication. Manifest absent means incomplete construction; a late sync failure can leave a published package and must not be blindly retried. No overwrite, no network, no arbitrary paths from IPC. Stable trusted directories and closed/host-owned source are required; filesystem races outside that trust boundary not solved. Directory clone does not rebase linked assets, does not guarantee completeness of external references, and is not an archive or integrity hash. The Light proof only includes catalog.snap and optional catalog.log of a procedural fixture; never claim a real user's library is portable. Manifest reopen only checks metadata, not actual native document reopening. Present means structurally accessible bounded payload, not validated native bytes. Original files remain intact. Project id 1 is private fixture only; production unique IDs remain host responsibility. M2 production blockers and independent PR #29 remain open. Native gate requires all earlier runtime tests, actual PNG export, byte comparisons and Home project/standalone roundtrip. No release certification.
