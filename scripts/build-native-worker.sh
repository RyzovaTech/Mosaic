#!/usr/bin/env bash
set -euo pipefail
case "${1:-}" in photocraft|filmcraft|vectorcraft|effectcraft|lightcraft|designcraft|pdfcraft) engine="$1";; *) exit 2;; esac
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
source="$root/adapters/$engine/native.rs"
if [[ "$engine" == photocraft || "$engine" == filmcraft ]]; then source="$root/adapters/$engine/proof.rs"; fi
python3 - "$source" "$root/adapters/worker-entry.rs" "$entry" "$engine" <<'PY'
import pathlib,sys
proof,entry,out,engine=sys.argv[1:]
src=pathlib.Path(proof).read_text()
prefix,marker,_=src.partition("\n#[test]")
if engine in ("photocraft","filmcraft") and not marker: raise SystemExit("missing proof boundary")
kind={"photocraft":"PhotoAdapter","filmcraft":"FilmAdapter","vectorcraft":"VectorAdapter","effectcraft":"EffectsAdapter","lightcraft":"LightAdapter","designcraft":"DesignAdapter","pdfcraft":"PdfAdapter"}[engine]
hook = """if std::env::args().nth(1).as_deref()==Some("--seed-test-catalog") { let path=std::env::args_os().nth(2).expect("fixture path"); seed_test_catalog(std::path::Path::new(&path)).expect("seed catalog"); return; }""" if engine=="lightcraft" else ""
pathlib.Path(out).write_text(prefix+"\n"+pathlib.Path(entry).read_text().replace("ENGINE_ADAPTER",kind).replace("WORKER_FIXTURE_HOOK",hook))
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
if [[ "$engine" == lightcraft ]]; then "$out/$engine-worker" --seed-test-catalog "$out/light-fixture"; fi
cleanup
trap - EXIT
git -C "$root" diff --exit-code -- "apps/$engine"
