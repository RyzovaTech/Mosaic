#!/usr/bin/env bash
set -euo pipefail
case "$1" in vectorcraft|filmcraft|effectcraft|lightcraft|designcraft|pdfcraft) engine="$1";; *) exit 2;; esac
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root/apps/$engine"
scratch="$(mktemp -d "$RUNNER_TEMP/mosaic-native-$engine.XXXXXX")"
chmod 700 "$scratch"
example="apps/$engine/examples"
entry="$example/mosaic_original_workspace.rs"
contract="$example/mosaic_host"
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
mkdir "$contract"
cp "$root/crates/mosaic-core/src/"{workspace,chrome,surface}.rs "$contract/"
cp "$root/integration/original-workspaces/$engine.rs" "$contract/engine.rs"
python3 - "$root/integration/original-workspaces/host.rs" "$entry" "$engine" <<'PY'
import pathlib,sys
src,out,engine=sys.argv[1:]
hook="fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>){self.exit();}" if engine in ("lightcraft","pdfcraft") else "fn on_exit(&mut self){self.exit();}"
pathlib.Path(out).write_text(pathlib.Path(src).read_text().replace("EXIT_HOOK",hook))
PY
export CARGO_TARGET_DIR="$scratch/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2
export PHOTOCRAFT_NO_PRINT=1
unset CRAFT_I18N_DIR CRAFT_I18N_REQUIRED
if [[ -f craft-i18n.rev ]]; then
  rev="$(tr -d '[:space:]' < craft-i18n.rev)"
  [[ "$rev" =~ ^[0-9a-f]{40}$ ]]
  git init -q "$scratch/i18n"
  git -C "$scratch/i18n" fetch --no-tags --depth=1 https://github.com/storytold/craft-i18n.git "$rev"
  git -C "$scratch/i18n" checkout --detach FETCH_HEAD
  [[ "$(git -C "$scratch/i18n" rev-parse HEAD)" == "$rev" ]]
  export CRAFT_I18N_DIR="$scratch/i18n" CRAFT_I18N_REQUIRED=1
fi
cargo +1.100.0 build --locked -p "$engine" --example mosaic_original_workspace
mkdir -p "$scratch/profile"/{home,config,data,cache,state,tmp} "$scratch/proof"
export HOME="$scratch/profile/home" XDG_CONFIG_HOME="$scratch/profile/config"
export XDG_DATA_HOME="$scratch/profile/data" XDG_CACHE_HOME="$scratch/profile/cache"
export XDG_STATE_HOME="$scratch/profile/state" TMPDIR="$scratch/profile/tmp"
export MOSAIC_PROOF_DIR="$scratch/proof"
timeout 120s xvfb-run -a "$CARGO_TARGET_DIR/debug/examples/mosaic_original_workspace" --private-proof-window 2>&1 | tee "$scratch/window.log"
grep -Fx "MOSAIC_HOST_FIXTURE_PASS $engine" "$scratch/window.log"
grep -Fx "MOSAIC_HOST_EXIT_PASS $engine" "$scratch/window.log"
cleanup
trap - EXIT
git -C "$root" diff --exit-code -- "apps/$engine"
echo "MOSAIC_ORIGINAL_WORKSPACE_PASS $engine"
