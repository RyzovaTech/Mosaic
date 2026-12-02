#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
scratch="$(mktemp -d "$RUNNER_TEMP/mosaic-composition.XXXXXX")"
chmod 700 "$scratch"
trap 'rm -rf -- "$scratch"' EXIT
build_peer() (
  engine="$1"
  cd "$root/apps/$engine"
  example="apps/$engine/examples"
  entry="$example/mosaic_composition_peer.rs"
  module="$example/mosaic_composition"
  test ! -e "$entry" && test ! -e "$module"
  created=0
  if [[ ! -d "$example" ]]; then mkdir "$example"; created=1; fi
  cleanup() {
    rm -f -- "$entry"
    rm -rf -- "$module" "$scratch/target-$engine" "$scratch/i18n-$engine"
    if [[ "$created" == 1 ]]; then rmdir "$example"; fi
  }
  trap cleanup EXIT
  mkdir "$module"
  cp "$root/integration/native-composition/peer.rs" "$entry"
  cp "$root/integration/native-composition/$engine.rs" "$module/editor.rs"
  export CARGO_TARGET_DIR="$scratch/target-$engine"
  export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2
  export PHOTOCRAFT_NO_PRINT=1
  unset CRAFT_I18N_DIR CRAFT_I18N_REQUIRED
  if [[ -f craft-i18n.rev ]]; then
    rev="$(tr -d '[:space:]' < craft-i18n.rev)"
    [[ "$rev" =~ ^[0-9a-f]{40}$ ]]
    git init -q "$scratch/i18n-$engine"
    git -C "$scratch/i18n-$engine" fetch --no-tags --depth=1 https://github.com/storytold/craft-i18n.git "$rev"
    git -C "$scratch/i18n-$engine" checkout --detach FETCH_HEAD
    [[ "$(git -C "$scratch/i18n-$engine" rev-parse HEAD)" == "$rev" ]]
    export CRAFT_I18N_DIR="$scratch/i18n-$engine" CRAFT_I18N_REQUIRED=1
  fi
  cargo +1.100.0 build --locked -p "$engine" --example mosaic_composition_peer
  cp "$CARGO_TARGET_DIR/debug/examples/mosaic_composition_peer" "$scratch/$engine"
  chmod 700 "$scratch/$engine"
)
build_peer photocraft
build_peer filmcraft
git -C "$root" diff --exit-code -- apps/photocraft apps/filmcraft
test -z "$(git -C "$root" status --porcelain --untracked-files=all -- apps/photocraft apps/filmcraft)"
mkdir "$scratch/runtime"
export MOSAIC_PRIVATE_XVFB=1 WGPU_BACKEND=vulkan
timeout 360s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/host.py" "$scratch/photocraft" "$scratch/filmcraft" "$scratch/runtime" 2>&1 | tee "$scratch/result.log"
grep -Fx 'MOSAIC_PREMAP_ATTACH_PASS photocraft' "$scratch/result.log"
grep -Fx 'MOSAIC_PREMAP_ATTACH_PASS filmcraft' "$scratch/result.log"
grep -Fx 'MOSAIC_CROSS_FORK_SWITCH_PASS Photo -> Film -> Photo; one native top-level' "$scratch/result.log"
grep -Fx 'MOSAIC_NATIVE_COMPOSITION_CANDIDATE_PASS' "$scratch/result.log"
test "$(grep -c '^MOSAIC_COMPOSITION_PEER_EXIT_PASS$' "$scratch/result.log")" = 2
echo MOSAIC_R12_1_CANDIDATE_GATE_PASS
