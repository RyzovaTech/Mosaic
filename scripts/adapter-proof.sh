#!/usr/bin/env bash
set -euo pipefail
case "${1:-}" in photocraft|filmcraft) engine="$1";; *) exit 2;; esac
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root/apps/$engine"
test -f Cargo.lock
export CARGO_TARGET_DIR="${RUNNER_TEMP:-$root/target}/adapter-proof-$engine"
unset CRAFT_I18N_DIR CRAFT_I18N_REQUIRED
export PHOTOCRAFT_NO_PRINT=1
i18n=""
testfile="crates/engine/tests/mosaic_adapter_proof.rs"
contract="crates/engine/tests/adapter_contract/mod.rs"
test ! -e "$testfile" && test ! -e "$(dirname "$contract")"
cleanup() {
  rm -f -- "$testfile" "$contract" "$(dirname "$contract")/bridge.rs" "$(dirname "$contract")/wire.rs"
  rmdir -- "$(dirname "$contract")"
  if [[ -n "$i18n" ]]; then rm -rf -- "$i18n"; fi
}
mkdir "$(dirname "$contract")"
trap cleanup EXIT
cp "$root/adapters/$engine/proof.rs" "$testfile"
cp "$root/crates/mosaic-core/src/adapter.rs" "$contract"
cp "$root/crates/mosaic-core/src/bridge/mod.rs" "$(dirname "$contract")/bridge.rs"
cp "$root/crates/mosaic-core/src/bridge/wire.rs" "$(dirname "$contract")/wire.rs"
if [[ -f craft-i18n.rev ]]; then
  rev="$(tr -d '[:space:]' < craft-i18n.rev)"
  [[ "$rev" =~ ^[0-9a-f]{40}$ ]]
  i18n="$(mktemp -d "${RUNNER_TEMP:-/tmp}/mosaic-adapter-i18n.XXXXXX")"
  git -C "$i18n" init -q
  git -C "$i18n" fetch --no-tags --depth=1 https://github.com/storytold/craft-i18n.git "$rev"
  git -C "$i18n" checkout --detach FETCH_HEAD
  [[ "$(git -C "$i18n" rev-parse HEAD)" == "$rev" ]]
  export CRAFT_I18N_DIR="$i18n" CRAFT_I18N_REQUIRED=1
fi
cargo +1.100.0 test --locked -p "$engine-engine" --test mosaic_adapter_proof
cleanup
trap - EXIT
git -C "$root" diff --exit-code -- "apps/$engine"
