#!/usr/bin/env bash
# Independent functional test suites; original tests, tolerances and fixtures.
set -euo pipefail
case "${1:-}" in
  photocraft) engine="$1"; extras=(engine-core engine-paint engine-vector) ;;
  vectorcraft) engine="$1"; extras=(render format) ;;
  filmcraft) engine="$1"; extras=(render export format golden) ;;
  effectcraft) engine="$1"; extras=(render) ;;
  lightcraft) engine="$1"; extras=(raw develop pipeline) ;;
  designcraft) engine="$1"; extras=(format render) ;;
  pdfcraft) engine="$1"; extras=(render organize edit) ;;
  *) echo "Expected one of seven Craft engines" >&2; exit 2 ;;
esac
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root/apps/$engine"
export CARGO_TARGET_DIR="${RUNNER_TEMP:-$root/target}/mosaic-functional-$engine"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export RUST_BACKTRACE=1
unset CRAFT_I18N_DIR CRAFT_I18N_REQUIRED FILMCRAFT_BLESS
export PHOTOCRAFT_NO_PRINT=1
# Match the established native baseline translation inputs.
if [[ -f craft-i18n.rev ]]; then
  rev="$(tr -d '[:space:]' < craft-i18n.rev)"
  [[ "$rev" =~ ^[0-9a-f]{40}$ ]]
  i18n="$(mktemp -d "${RUNNER_TEMP:-/tmp}/mosaic-functional-i18n.XXXXXX")"
  trap 'rm -rf -- "$i18n"' EXIT
  git -C "$i18n" init -q
  git -C "$i18n" fetch --no-tags --depth=1 https://github.com/storytold/craft-i18n.git "$rev"
  git -C "$i18n" checkout --detach FETCH_HEAD
  [[ "$(git -C "$i18n" rev-parse HEAD)" == "$rev" ]]
  export CRAFT_I18N_DIR="$i18n" CRAFT_I18N_REQUIRED=1
fi
test -f Cargo.lock
# Discover exact package identities from their manifests rather than assume a prefix.
packages=("$engine-engine")
for crate in "${extras[@]}"; do
  name="$(python3 -c 'import sys,tomllib; print(tomllib.load(open(sys.argv[1],"rb"))["package"]["name"])' "crates/$crate/Cargo.toml")"
  packages+=("$name")
done
cargo +1.100.0 metadata --locked --no-deps --format-version 1 | python3 -c '
import json,sys
from pathlib import Path
m=json.load(sys.stdin)
if Path(m["workspace_root"]).resolve()!=Path.cwd().resolve():
    raise SystemExit("Incorrect independent workspace")
names={p["name"] for p in m["packages"]}
if not set(sys.argv[1:])<=names:
    raise SystemExit("Missing selected workspace packages")
print("Verified packages:", ", ".join(sys.argv[1:]))
' "${packages[@]}"
args=()
for name in "${packages[@]}"; do args+=(-p "$name"); done
printf 'FUNCTIONAL_SCOPE %s %s\n' "$engine" "${packages[*]}"
rustc +1.100.0 --version
df -h .
# Run all default-feature lib and integration test targets of selected packages.
# Do not use filters, --skip, --ignored, golden regeneration, or failure suppression.
cargo +1.100.0 test --locked "${args[@]}" --lib --tests
git -C "$root" diff --exit-code -- "apps/$engine"
printf 'FUNCTIONAL_PASS %s\n' "$engine"
