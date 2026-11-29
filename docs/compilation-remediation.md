# Phase 2B.3 — compilation and reproducibility remediation

Baseline: PR #6 merge `fabd9b2dc67b1c186a41ede33939fcbfb5e18857`. PR #4's seven Linux native binary builds and selected engine library tests passed. PR #6's eight metadata jobs and three regression checks passed; all 6,402 Craft lock entries are accounted for under all-feature resolution (82 recovered), and warm-cache offline metadata agrees. This is not a compilation test of optional features.

## Confirmed engineering gap

The Mosaic-owned root workspace has no committed Cargo.lock and shell CI uses floating stable Rust and unlocked commands. A later resolution can silently select different versions. Generate the shell lock with the already used Rust 1.100.0 baseline, record it without touching any imported engine lockfile, then validate pinned locked shell build/test/check. Do not invent lock entries or silently change dependency versions. The declared Rust 1.85 minimum must be assessed against the actual generated graph, not inferred from a green newer compiler.

No Craft compilation failure is currently evidenced in the verified default Linux matrix. Do not rewrite imported source to manufacture fixes. If a reproducible failure occurs, capture compiler/test output, distinguish environment errors, and keep original tests intact.

## Remaining scope

- Root lock bootstrap: pending CI evidence; temporary read-only workflow, no automatic repository writes.
- Pin shell verification toolchain and require locked commands after the generated lock is reviewed.
- Verify engine source inventory remains unchanged.
- Preserve independent workspaces, native formats, and original dependency revisions.
- Optional feature compilation, Windows/macOS and graphical runtime validation are separate unverified scopes.
- Restricted public-source branding, license obligations and cold offline compilation are outstanding gates, not cleared by this build fix. No visibility, license, or original-source change authorized by this PR.
