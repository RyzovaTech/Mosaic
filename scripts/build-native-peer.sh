#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
engine="$1"
output="$(realpath "$2")"
[[ -d "$output" && ! -e "$output/binary" ]]
scratch="$(mktemp -d "$RUNNER_TEMP/mosaic-native-build.XXXXXX")"
chmod 700 "$scratch"
trap 'rm -rf -- "$scratch"' EXIT
case "$engine" in
  host)
    cd "$root"
    CARGO_TARGET_DIR="$scratch/root-target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 cargo +1.100.0 build --locked -p mosaic --bin mosaic-native-composition
    cp "$scratch/root-target/debug/mosaic-native-composition" "$output/binary"
    chmod 700 "$output/binary"
    ;;
  photocraft|filmcraft|vectorcraft|effectcraft|lightcraft|designcraft|pdfcraft)
    build_peer() (
      engine="$1"
      cd "$root/apps/$engine"
      example="apps/$engine/examples"
      entry="$example/mosaic_composition_batch.rs"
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
      cp "$root/crates/mosaic-core/src/workspace.rs" "$module/workspace.rs"
      cp "$root/crates/mosaic-core/src/document_service.rs" "$module/document_service.rs"
      cp "$root/crates/mosaic-core/src/file_admission.rs" "$module/file_admission.rs"
      cp "$root/crates/mosaic-core/src/native_document_flow.rs" "$module/native_document_flow.rs"
      cp "$root/crates/mosaic-core/src/save_publication.rs" "$module/save_publication.rs"
      cp "$root/integration/native-composition/batch-$engine.rs" "$module/editor.rs"
      python3 - "$root/integration/native-composition/batch-peer.rs" "$entry" "$engine" <<'PY'
import pathlib,sys
src,out,engine=sys.argv[1:]
hook="fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>){" if engine in ("lightcraft","pdfcraft") else "fn on_exit(&mut self){"
pathlib.Path(out).write_text(pathlib.Path(src).read_text().replace("EXIT_HOOK",hook))
PY
      export CARGO_TARGET_DIR="$scratch/target-$engine"
      export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2 PHOTOCRAFT_NO_PRINT=1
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
      cargo +1.100.0 build --locked -p "$engine" --example mosaic_composition_batch
      cp "$CARGO_TARGET_DIR/debug/examples/mosaic_composition_batch" "$output/binary"
      chmod 700 "$output/binary"
    )
        build_peer "$engine"
    ;;
  *) echo "Unknown native build target" >&2; exit 2 ;;
esac
cd "$root"
git diff --exit-code -- apps/photocraft apps/filmcraft apps/vectorcraft apps/effectcraft apps/lightcraft apps/designcraft apps/pdfcraft Cargo.lock
test -s "$output/binary"
echo "MOSAIC_NATIVE_BUILD_PASS $engine"
