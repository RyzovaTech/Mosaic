# Phase 2B.3 — compilation and reproducibility remediation

PR #6 merge `fabd9b2dc67b1c186a41ede33939fcbfb5e18857` closed the engineering dependency coverage milestone: 6,402 Craft lock entries accounted for, 82 recovered by all-feature metadata, eight warm-cache offline metadata checks passed. The seven original default Linux native builds and selected engine tests also passed in PR #4. None of these results proves full optional-feature compilation or cold offline builds.

## Shell reproducibility fix

The root Mosaic workspace had no committed Cargo.lock and CI selected floating stable Rust with unlocked commands. The original bootstrap-only PR #7 head `3df7f81db549de9a974ab6cb5271b4faaebfde06` generated the exact root lock in [run 46238394447](https://github.com/RyzovaTech/Mosaic/actions/runs/46238394447) with Rust 1.100.0; bootstrap and regression checks passed. The lock was reconstructed verbatim from the runner output and independently checked against the runner SHA-256:

`79914a8b80258ab92fffcbdfada7dbfc0132e15c2a651e8d6331a607e34aecf4`

Length: 100441 bytes. Package entries: 393. No engine lockfile or dependency declaration was changed.

The generated metadata declares 11 packages above the previous advertised Rust 1.85 minimum, with the maximum declared requirement at Rust 1.88 (including image and ICU packages). Raise the Mosaic-owned workspace minimum to 1.88 rather than arbitrarily downgrading dependencies. This is a metadata-derived candidate minimum pending actual CI. Verify full shell test/check/build with both 1.88.0 and the established 1.100.0 baseline using --locked; require unchanged Cargo.lock. Do not pin a root rust-toolchain.toml because it could implicitly affect independently imported workspaces. Use explicit compiler versions in shell CI and local commands.

```sh
rustup toolchain install 1.100.0 --profile minimal
cargo +1.100.0 test --locked --workspace
cargo +1.100.0 check --locked --workspace --all-targets
cargo +1.100.0 build --locked --workspace
```

The bootstrap workflow is removed from the final diff; historical runner evidence remains linked. The coverage workflow now consumes the committed shell lock rather than generating a floating snapshot.

## Gates and limitations

- Require both pinned shell checks and upstream source inventory to pass before merge; do not label the 1.88 minimum tested until CI passes.
- No evidenced default Linux Craft compilation failure currently warrants imported code modification. Preserve independent workspaces, engine lockfiles and original tests.
- Optional features, Windows/macOS, runtime creative workflows and true offline compilation remain unverified.
- ArtCraft branding in public source, third-party obligations, security review and Mosaic-owned license selection remain outstanding release gates. No visibility or licensing change implied.
