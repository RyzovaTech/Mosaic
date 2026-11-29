# Phase 2B.2 — coverage follow-up and open gates

PR #5 merged at `327be19be5f96d902e5859bc2289957817c254fc` after all eleven checks passed. Its inventory and evidence collection are complete at that revision; full package/asset clearance is not established.

The default metadata inventory has 82 unmatched lock entries (PhotoCraft 5, FilmCraft 76, LightCraft 1). This follow-up compares exact package identities under default and all-feature Cargo resolution, prints unmatched identities and license-expression counts, and checks warm-cache offline metadata equivalence. It does not compile all features, test every target, prove a cold offline build, or validate every license expression or obligation.

The Mosaic shell has no committed root Cargo.lock at the merged audit baseline. The workflow generates a transient shell lockfile to obtain a separately identified dependency snapshot. This is not reproducibility across dates. Commit a reviewed root lockfile in a dedicated change if stable application builds are required; no dependency selections are changed by this audit.

## Existing public-source exposure

The repository API reports public visibility as of this review. All seven imported source trees contain separately restricted ArtCraft marks under their original brand terms. The scope of those terms and any permission already obtained must be verified. This is an immediate maintainer review item, not just a future binary-release item. Avoid further redistribution of restricted assets pending that review. Options include obtaining written permission or changing access and removing/replacing restricted marks from distributed source and artifacts. A deletion in a later commit does not remove historical copies, clones or forks. Do not rewrite history, change visibility or remove original provenance without appropriate maintainer authorization. Keep upstream copyrights and lawful attribution.

## Outstanding gates

- Inspect expanded-coverage results, investigate residual unmatched identities and review actual license texts and obligations; an automated report is not legal approval.
- Audit non-Cargo inputs, optional target/feature combinations, assets, codecs, downloaded models, fonts, native dependencies and release-specific SBOM and security advisories.
- Prove offline builds only with provisioned, pinned inputs and actual network-disabled compilation and tests.
- Owner must choose Mosaic-owned code license; MIT OR Apache-2.0 is a candidate, not an adopted policy.
- Clear restricted branding and redistribution rights before release. No license selection, publication, visibility change or imported source modification is authorized by this audit change.

The follow-up is evidence-only. Existing engine build boundaries and lockfiles stay unchanged.
