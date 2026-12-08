# Phase 2A.1 — full source independence

The original Phase 2A gitlinks are replaced by ordinary Git directory trees. The import uses pinned upstream Git objects, including binary blobs, not file-by-file reconstruction. No upstream code is executed during import. Each engine remains excluded from the root Cargo workspace.

## Exact provenance

| Path | Upstream commit | Upstream tree |
| --- | --- | --- |
| `apps/photocraft` | [`7199576`](https://github.com/storytold/photocraft/commit/7199576a936087c52b0febe1b884885e163462e9) | `05a19c3f8b93d839f07c2730888c4ff7a6ff710b` |
| `apps/vectorcraft` | [`c6e0514`](https://github.com/storytold/vectorcraft/commit/c6e0514cbe0f8494d6fdf71024718f78a0b2d9ba) | `8e3694458a557dfa30e575997153398419f28d40` |
| `apps/filmcraft` | [`8df7ab5`](https://github.com/storytold/filmcraft/commit/8df7ab5ee6212abc56ac80dff235e3b6443cbd57) | `f4fbccc95bb4eb9a5716371ea87545269a10720d` |
| `apps/effectcraft` | [`98ea124`](https://github.com/storytold/effectcraft/commit/98ea1248ceee0f15dcfedfe10255aa3e41c997ff) | `77444186ba9aca2815127e339db54040630acda5` |
| `apps/lightcraft` | [`2d62488`](https://github.com/storytold/lightcraft/commit/2d62488dd26687ed61320e53ebb97332939cdbc3) | `9ae0547062a962439ea2570e0a10fa114b541b40` |
| `apps/designcraft` | [`a3c3f68`](https://github.com/storytold/designcraft/commit/a3c3f6856799308503425b608a501dd045a3f4e4) | `00d5991af78d935b0d77f51cf4cabf3b1621001b` |
| `apps/pdfcraft` | [`ec8703a`](https://github.com/storytold/pdfcraft/commit/ec8703ab893317d90548ec3a1fff796eb8c2c877) | `8e56343ba27d24695ac53139bfb1d051fa18dd5d` |

Machine-readable provenance: [upstream-pins.json](upstream-pins.json). The one-time import workflow fetches all seven commits, confirms each upstream tree hash, rejects nested Gitlinks and suspected LFS pointers, stages original trees under apps/, and verifies exact subtree identity before pushing a fast-forward import commit to the dedicated branch. The source inventory check validates the checked-out import with no submodule initialization. The import must succeed before this phase is complete.

Each upstream project declares MIT OR Apache-2.0. All original license and NOTICE files, source, original branding and asset attribution remain intact for provenance. Do not package or distribute restricted ArtCraft marks in an independent product. Audit bundled assets, third-party dependencies and trademark terms before release. Mosaic-owned contributions are now licensed under Apache-2.0; see the root LICENSE and NOTICE. The original upstream licenses and separate brand/asset terms remain unchanged.

Once the import is complete, ordinary Git clone retrieves the tracked source files. The upstream repository need not be contacted to retrieve those files. This does not vendor external Cargo dependencies or craft-libs, and does not imply offline builds. Original upstream commit history is not included, only exact source snapshots and provenance. Any LFS content, generated files or other external assets need separate review.

The source gate compares each subtree hash to the exact recorded pin. The table above records the historical initial import; the JSON inventory is authoritative for current pins. Reviewed exact upstream updates use the [M.10 candidate procedure](m10-release-architecture.md); preserve provenance and never bypass source or native checks. Phase 2B independently builds each engine; no engine functionality, embedding or Live Linking is verified by this milestone.
