#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root/apps/photocraft"
test -f Cargo.lock
scratch="$(mktemp -d "$RUNNER_TEMP/mosaic-original-ui.XXXXXX")"
chmod 700 "$scratch"
example=apps/photocraft/examples
entry="$example/mosaic_original_ui_host.rs"
contract="$example/mosaic_chrome"
test ! -e "$entry" && test ! -e "$contract"
created=0
if [[ ! -d "$example" ]]; then mkdir "$example"; created=1; fi
cleanup() {
  rm -f -- "$entry"
  rm -rf -- "$contract"
  if [[ "$created" == 1 ]]; then rmdir "$example"; fi
  rm -rf -- "$scratch"
}
trap cleanup EXIT
cp "$root/integration/original-photo/host.rs" "$entry"
mkdir "$contract"
cp "$root/crates/mosaic-core/src/workspace.rs" "$root/crates/mosaic-core/src/chrome.rs" "$root/crates/mosaic-core/src/surface.rs" "$contract/"
export CARGO_TARGET_DIR="$scratch/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=2
export PHOTOCRAFT_NO_PRINT=1
unset CRAFT_I18N_DIR CRAFT_I18N_REQUIRED
rev="$(tr -d '[:space:]' < craft-i18n.rev)"
[[ "$rev" =~ ^[0-9a-f]{40}$ ]]
git init -q "$scratch/i18n"
git -C "$scratch/i18n" fetch --no-tags --depth=1 https://github.com/storytold/craft-i18n.git "$rev"
git -C "$scratch/i18n" checkout --detach FETCH_HEAD
[[ "$(git -C "$scratch/i18n" rev-parse HEAD)" == "$rev" ]]
export CRAFT_I18N_DIR="$scratch/i18n" CRAFT_I18N_REQUIRED=1
cargo +1.100.0 test --locked -p photocraft --example mosaic_original_ui_host --no-run
cargo +1.100.0 build --locked -p photocraft --example mosaic_original_ui_host
# Keep existing toolchain/cache paths but isolate the runtime profile.
export CARGO_HOME="$(printenv CARGO_HOME || printf '%s/.cargo' "$HOME")"
export RUSTUP_HOME="$(printenv RUSTUP_HOME || printf '%s/.rustup' "$HOME")"
mkdir -p "$scratch/profile"/{home,config,data,cache,state,tmp} "$scratch/proof"
export HOME="$scratch/profile/home" XDG_CONFIG_HOME="$scratch/profile/config"
export XDG_DATA_HOME="$scratch/profile/data" XDG_CACHE_HOME="$scratch/profile/cache"
export XDG_STATE_HOME="$scratch/profile/state" TMPDIR="$scratch/profile/tmp"
export MOSAIC_PROOF_DIR="$scratch/proof"
timeout 180s xvfb-run -a cargo +1.100.0 test --locked --offline -p photocraft --example mosaic_original_ui_host tests::original_panel_gesture_edits_hosted_session -- --exact --nocapture 2>&1 | tee "$scratch/gesture.log"
grep -q MOSAIC_ORIGINAL_PHOTO_GESTURE_PASS "$scratch/gesture.log"
timeout 180s xvfb-run -a cargo +1.100.0 test --locked --offline -p photocraft --example mosaic_original_ui_host shell_tests::native_workspace_and_document_switching -- --exact --nocapture 2>&1 | tee "$scratch/tabs.log"
grep -q MOSAIC_NATIVE_SHELL_TABS_PASS "$scratch/tabs.log"
timeout 90s xvfb-run -a "$CARGO_TARGET_DIR/debug/examples/mosaic_original_ui_host" --private-proof-window 2>&1 | tee "$scratch/window.log"
grep -q MOSAIC_ORIGINAL_PHOTO_WINDOW_PASS "$scratch/window.log"
grep -q MOSAIC_ORIGINAL_PHOTO_EXIT_PASS "$scratch/window.log"
grep -q MOSAIC_NATIVE_SHELL_WINDOW_PASS "$scratch/window.log"
cleanup
trap - EXIT
git -C "$root" diff --exit-code -- apps/photocraft
echo MOSAIC_ORIGINAL_PHOTO_PROOF_PASS
