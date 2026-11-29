# Phase 2B.1 — independent native build baseline

The seven exact imported upstream trees remain unchanged. The baseline builds each native desktop binary and runs its engine crate's library unit tests from the corresponding vendored Cargo workspace. No application embedding or launch is attempted. No upstream source, manifests, lockfiles, tests, or features are modified to make the baseline pass.

## Scope

- Linux hosted runner, seven independent matrix jobs, fail-fast disabled, at most two in parallel, 100-minute maximum per job. Read-only repository permissions; no deployment or publishing.
- Rust 1.100.0, the pinned compiler in the imported PhotoCraft toolchain file, chosen as a common baseline; all seven workspace manifests declare minimum Rust 1.95. This is not a minimum-version test.
- Native system prerequisites derived from the imported upstream CI configurations, plus common build tools.
- Verify the actual Cargo workspace root and desktop/engine package names before compiling.
- Use each engine's own Cargo.lock with --locked and default desktop features, separate target directories, no shared build cache, debug info disabled for the baseline to limit disk use.
- PhotoCraft and PdfCraft's checked-in craft-i18n.rev pins are fetched exactly; other workspaces retain their default catalog handling.
- Require a real executable after cargo build and run the engine library tests without ignoring failures. The matrix intentionally does not run the seven complete upstream CI suites, optional feature matrix, integration tests, graphical launch tests, performance checks, or cross-platform builds. PhotoCraft optional HEIF and FilmCraft optional neural/speech features are not enabled by this baseline.

## Reproduce

Install Rust 1.100.0 and the Linux prerequisites in the workflow, then run:

```sh
bash scripts/engine-baseline.sh photocraft
```

Replace photocraft with any of the seven directory names. Network access is still required for uncached Cargo dependencies and pinned translation catalogs. The build may be heavy; the workflow limits concurrency, not total Actions usage.

## Results policy

A successful job means the locked default native binary linked and the selected engine library unit tests passed. A missing dependency, lockfile mismatch, compiler error, timeout, disk exhaustion or failing test is a failed baseline, not a successful engine. Capture exact first failures before fixing them in Phase 2B.3. Some upstream tooling may assume its own Git repository root; any monorepo-specific issue should be isolated and corrected explicitly, not bypassed by weakening the tests.

Phase 2B.2 separately audits external shared dependencies and license obligations. Phase 2B.4 verifies actual engine workflows; Phase 2C designs the bridge. This baseline does not claim production readiness.
