#!/usr/bin/env bash
set -euo pipefail
case "${1:-}" in
  photocraft|vectorcraft|filmcraft|effectcraft|lightcraft|designcraft|pdfcraft) engine="$1" ;;
  *) echo "Expected one of the seven Craft engine names" >&2; exit 2 ;;
esac
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root/apps/$engine"
export CARGO_TARGET_DIR="${RUNNER_TEMP:-$root/target}/mosaic-baseline-$engine"
export CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG=0
export CARGO_PROFILE_TEST_DEBUG=0
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export CRAFT_I18N_REQUIRED=0
unset CRAFT_I18N_DIR
# Use the original per-engine catalog pin, without invoking a floating upstream action.
if [[ -f craft-i18n.rev ]]; then
  rev="$(tr -d '[:space:]' < craft-i18n.rev)"
  [[ "$rev" =~ ^[0-9a-f]{40}$ ]]
  i18n="$(mktemp -d "${RUNNER_TEMP:-/tmp}/mosaic-i18n-$engine.XXXXXX")"
  trap 'rm -rf -- "$i18n"' EXIT
  git -C "$i18n" init -q
  git -C "$i18n" fetch --no-tags --depth=1 https://github.com/storytold/craft-i18n.git "$rev"
  git -C "$i18n" checkout --detach FETCH_HEAD
  [[ "$(git -C "$i18n" rev-parse HEAD)" == "$rev" ]]
  export CRAFT_I18N_DIR="$i18n"
  export CRAFT_I18N_REQUIRED=1
else
  unset CRAFT_I18N_REQUIRED
fi

printf '\n== %s: toolchain and resources ==\n' "$engine"
rustc +1.100.0 --version --verbose
cargo +1.100.0 --version
df -h .
test -f Cargo.lock
# Fail rather than accidentally building the outer Mosaic workspace.
cargo +1.100.0 metadata --locked --no-deps --format-version 1 | python3 -c '
import json, os, sys
from pathlib import Path
m = json.load(sys.stdin)
assert Path(m["workspace_root"]).resolve() == Path.cwd().resolve(), m["workspace_root"]
names = {p["name"] for p in m["packages"]}
assert {sys.argv[1], sys.argv[1] + "-engine"} <= names, names
print("Verified independent Cargo workspace:", m["workspace_root"])
' "$engine"
printf '\n== %s: locked native desktop build ==\n' "$engine"
cargo +1.100.0 build --locked -p "$engine" --bin "$engine"
test -x "$CARGO_TARGET_DIR/debug/$engine"
printf '\n== %s: locked engine library tests ==\n' "$engine"
cargo +1.100.0 test --locked -p "$engine-engine" --lib
printf '\n== %s: baseline passed ==\n' "$engine"
df -h .
