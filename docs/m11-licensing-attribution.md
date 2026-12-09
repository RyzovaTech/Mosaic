# M.11.1–M.11.10 — licensing and attribution

Founder-selected license: Apache License, Version 2.0 for Mosaic-owned contributions only. The root license contains the complete standard Sections 1–9 text preserved in the pinned PhotoCraft LICENSE-APACHE. Root NOTICE credits the original ArtCraft Team and contributors without implying endorsement. Both Mosaic Rust packages inherit the workspace license and are explicitly not publishable to a package registry. Original engine trees, notices and lockfiles remain untouched.

| Phase | Scope |
|---|---|
| M11.1 | Root Apache-2.0 text and Mosaic Cargo declarations |
| M11.2 | Exact seven upstream code licenses and NOTICE preservation |
| M11.3 | Existing lock/metadata review retained; exact eight lock blob baseline recorded |
| M11.4 | Mosaic root NOTICE, copyright scope and third-party boundary |
| M11.5 | Plain-text attribution, no partnership or endorsement claim |
| M11.6 | Review all seven original brand-license files and individual app-icon licenses |
| M11.7 | Restricted brand-directory asset inventory; other asset review remains incomplete |
| M11.8 | Explicit fail-closed distribution gate and release evidence blocker |
| M11.9 | Automated exact source/notice/lock integrity tests in source inventory CI |
| M11.10 | Documented legal readiness assessment, not legal clearance |

## Immediate maintainer issue: existing public source exposure

The GitHub repository API reports public visibility at the M11 review. All seven original docs/brand/LICENSE-brand.txt files expressly exclude ArtCraft marks from their open-source code license, limit use, and require removal/replacement in published or distributed modified/derived work unless applicable written permission has been obtained. This includes potential embedded marks in native binaries or documentation. This review does not establish any permission. The individual original app-icon files have separately declared MIT OR Apache-2.0 artwork terms; that is not a grant of ArtCraft trademark rights.

**Public distribution remains blocked.** Pause further public release/installer/source distribution and promptly review current repository visibility, existing artifacts and historical copies with the maintainer. Obtain appropriate written permission from the rights holder or prepare a reviewed clean independent distribution without restricted marks. Consider access restriction immediately with owner authorization, including review of existing artifacts, clones/forks and history. A later deletion alone cannot retract historical copies. No history rewrite, visibility change, third-party source edits, brand permission request, or artifact deletion was performed in M11. Exact source preservation remains a development constraint, not an excuse to distribute restricted assets. Do not copy upstream logos into Mosaic's branding. Plain-text acknowledgment is not permission to use marks or imply official support.

## Original licenses and asset obligations

Every engine retains its original LICENSE-MIT, LICENSE-APACHE, NOTICE, brand license and app-icon license, and all other tracked files. docs/legal-review.json records exact Git tree and required notice blob identities plus the original docs/brand directory files. Existing dependency review documents record 6,402 entries across seven original engine lockfiles and root declaration evidence, not a complete dependency legal analysis. All eight current lockfile blob identities are bound to the legal inventory. No new dependency selection or relicensing is performed.

Previous review identified SIL OFL fonts, ISC/MIT icons, SCOWL dictionary, BSD-3-Clause model/codec assets, CC-BY data, PDF backend/CMap notices, Unicode data, translations and optional font/model inputs. See dependency-review-findings.md, dependency-audit.md, dependency-coverage-followup.md, git-license-evidence.json and original per-engine NOTICE/ATTRIBUTION files. The upstream declarations are evidence, not independent verification of all rights. Review actual selected dependency license texts and exceptions, every redistributed asset and its source, external build inputs, system libraries, codec/patent issues and target-specific packages. Generate a release-specific SBOM and complete distribution license/NOTICE bundle from actual binary inputs. Retain attribution and identify modified files where required. No broad licensing claim applies to the entire monorepo.

## Validation

Run python3 scripts/test_legal_audit.py and python3 scripts/audit_legal.py from a clean checkout. The latter checks tracked source/notice/lock identities, original brand and icon terms, root Apache text and package declarations. python3 scripts/audit_legal.py --distribution deliberately refuses at this baseline. CI expects the refusal. A successful inventory is not a legal opinion or approval. Re-review changed upstream trees, notices, assets and lockfiles before updating this evidence. Actual package-specific rights, asset removals/replacements or permissions, SBOM, distribution notices, security/platform validation and human approval must be documented before replacing the blocked policy. Founder should confirm rights and obtain appropriate legal review before any public release.
