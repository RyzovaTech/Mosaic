#!/usr/bin/env bash
set -euo pipefail
case "${1:-}" in photocraft|filmcraft) engine="$1";; *) exit 2;; esac
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="$(realpath "$2")"
test -d "$out"
cd "$root/apps/$engine"
test -f Cargo.lock
scratch="$(mktemp -d "${RUNNER_TEMP:-/tmp}/mosaic-worker-$engine.XXXXXX")"
export CARGO_TARGET_DIR="$scratch/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export PHOTOCRAFT_NO_PRINT=1
unset CRAFT_I18N_DIR CRAFT_I18N_REQUIRED
example="crates/engine/examples"
entry="$example/mosaic_runtime_worker.rs"
contract="$example/adapter_contract"
test ! -e "$entry" && test ! -e "$contract"
created=0
if [[ ! -d "$example" ]]; then mkdir "$example"; created=1; fi
cleanup() {
  rm -f -- "$entry"
  rm -rf -- "$contract" "$scratch"
  if [[ "$created" == 1 ]]; then rmdir "$example"; fi
}
trap cleanup EXIT
mkdir "$contract"
# Reuse the exact verified native adapter implementation, not a second copy.
python3 - "$root/adapters/$engine/proof.rs" "$root/adapters/worker-entry.rs" "$entry" "$engine" <<'PY'
import pathlib,sys
proof,entry,out,engine=sys.argv[1:]
src=pathlib.Path(proof).read_text()
prefix,marker,_=src.partition("\n#[test]")
if not marker: raise SystemExit("missing proof boundary")
kind={"photocraft":"PhotoAdapter","filmcraft":"FilmAdapter"}[engine]
pathlib.Path(out).write_text(prefix+"\n"+pathlib.Path(entry).read_text().replace("ENGINE_ADAPTER",kind))
PY
cp "$root/crates/mosaic-core/src/adapter.rs" "$contract/mod.rs"
cp "$root/crates/mosaic-core/src/bridge/mod.rs" "$contract/bridge.rs"
cp "$root/crates/mosaic-core/src/bridge/wire.rs" "$contract/wire.rs"
cp "$root/crates/mosaic-core/src/runtime.rs" "$contract/runtime.rs"
if [[ -f craft-i18n.rev ]]; then
  rev="$(tr -d '[:space:]' < craft-i18n.rev)"
  [[ "$rev" =~ ^[0-9a-f]{40}$ ]]
  git init -q "$scratch/i18n"
  git -C "$scratch/i18n" fetch --no-tags --depth=1 https://github.com/storytold/craft-i18n.git "$rev"
  git -C "$scratch/i18n" checkout --detach FETCH_HEAD
  [[ "$(git -C "$scratch/i18n" rev-parse HEAD)" == "$rev" ]]
  export CRAFT_I18N_DIR="$scratch/i18n" CRAFT_I18N_REQUIRED=1
fi
cargo +1.100.0 build --locked -p "$engine-engine" --example mosaic_runtime_worker
install -m 700 "$CARGO_TARGET_DIR/debug/examples/mosaic_runtime_worker" "$out/$engine-worker"
cleanup
trap - EXIT
git -C "$root" diff --exit-code -- "apps/$engine"
