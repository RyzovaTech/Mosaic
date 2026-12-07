#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
scratch="$(mktemp -d "$RUNNER_TEMP/mosaic-r12-batch.XXXXXX")"
chmod 700 "$scratch"
trap 'rm -rf -- "$scratch"' EXIT
mkdir "$scratch/bins" "$scratch/runtime" "$scratch/preflight"
cd "$root"
CARGO_TARGET_DIR="$scratch/root-target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 cargo +1.100.0 build --locked -p mosaic --bin mosaic-native-composition
cp "$scratch/root-target/debug/mosaic-native-composition" "$scratch/host"
rm -rf "$scratch/root-target"
export MOSAIC_PRIVATE_XVFB=1 WGPU_BACKEND=vulkan
timeout 120s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/preflight" --chooser-only 2>&1 | tee "$scratch/preflight.log"
grep -Fx MOSAIC_R12_NATIVE_CHOOSER_PREFLIGHT_PASS "$scratch/preflight.log"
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
  cp "$CARGO_TARGET_DIR/debug/examples/mosaic_composition_batch" "$scratch/bins/$engine"
  chmod 700 "$scratch/bins/$engine"
)
for engine in photocraft filmcraft; do
  build_peer "$engine"
  echo "MOSAIC_R12_LOCKED_PEER_BUILD_PASS $engine"
done
mkdir "$scratch/menu-preflight"
timeout 900s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/menu-preflight" --menu-preflight 2>&1 | tee "$scratch/menu-preflight.log"
grep -Fx MOSAIC_MENU_PREFLIGHT_PASS "$scratch/menu-preflight.log"
grep -Fx MOSAIC_R12_PHOTO_FILM_POINTER_MENUS_PASS "$scratch/menu-preflight.log"
grep -Fx MOSAIC_R12_PHOTO_FILM_SWITCH_COMMANDS_PASS "$scratch/menu-preflight.log"
grep -Fx MOSAIC_R12_RUST_SHELL_EXIT_PASS "$scratch/menu-preflight.log"
# Photo/Film preflight saved both native documents; fail early on fresh-process restoration.
mkdir -p "$scratch/restart-preflight/restart-fixtures"
cp "$scratch/menu-preflight/photocraft/composition.pcraft" "$scratch/menu-preflight/photocraft/photo-pixels.bin" \
  "$scratch/menu-preflight/filmcraft/composition.fcproj" "$scratch/restart-preflight/restart-fixtures/"
timeout 240s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/restart-preflight" --restart-only 2>&1 | tee "$scratch/restart-preflight.log"
grep -Fx MOSAIC_R12_FRESH_PROCESS_DOCUMENT_REOPEN_PASS "$scratch/restart-preflight.log"
grep -Fx MOSAIC_R12_RUST_SHELL_EXIT_PASS "$scratch/restart-preflight.log"
echo MOSAIC_RESTART_PREFLIGHT_PASS
mkdir "$scratch/live-files"
timeout 360s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/live-files" --live-files-only 2>&1 | tee "$scratch/live-files.log"
grep -Fx MOSAIC_R13_LIVE_FILE_SERVICE_PASS "$scratch/live-files.log"
mkdir -p "$scratch/auto-restore/restart-fixtures"
cp "$scratch/live-files/session.manifest" "$scratch/live-files/photocraft/composition.pcraft" "$scratch/live-files/photocraft/photo-pixels.bin" \
  "$scratch/live-files/filmcraft/composition.fcproj" "$scratch/auto-restore/restart-fixtures/"
timeout 420s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/auto-restore" --auto-restore 2>&1 | tee "$scratch/auto-restore.log"
grep -Fx MOSAIC_R13_AUTO_RESTORE_PASS "$scratch/auto-restore.log"
grep -Fx MOSAIC_R13_AUTO_RESTORE_ADMITTED "$scratch/auto-restore.log"
grep -Fx MOSAIC_R12_RUST_SHELL_EXIT_PASS "$scratch/auto-restore.log"
echo MOSAIC_R13_SAVED_DOCUMENT_GATE_PASS
mkdir "$scratch/native-link"
timeout 480s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/native-link" --link-only 2>&1 | tee "$scratch/native-link.log"
grep -Fx "MOSAIC_NATIVE_LINK_REVISION_PASS 1" "$scratch/native-link/host.log"
grep -Fx "MOSAIC_NATIVE_LINK_REVISION_PASS 2" "$scratch/native-link/host.log"
grep -Fx MOSAIC_PHOTO_FILM_NATIVE_LIVE_LINK_PASS "$scratch/native-link.log"
grep -Fx MOSAIC_M4_PAUSE_MISSING_RECOVERY_PASS "$scratch/native-link.log"
grep -Fx MOSAIC_M4_SNAPSHOT_INDEPENDENT_PASS "$scratch/native-link.log"
grep -Fx MOSAIC_R12_RUST_SHELL_EXIT_PASS "$scratch/native-link.log"
echo MOSAIC_M4_NATIVE_LINK_GATE_PASS
for engine in vectorcraft effectcraft lightcraft designcraft pdfcraft; do
  build_peer "$engine"
  echo "MOSAIC_R12_LOCKED_PEER_BUILD_PASS $engine"
done
mkdir "$scratch/m1"
timeout 600s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/m1" --m1-only 2>&1 | tee "$scratch/m1.log"
for engine in photocraft filmcraft vectorcraft effectcraft lightcraft designcraft pdfcraft; do
  grep -Fx "MOSAIC_M1_NATIVE_DOCUMENT_PASS $engine" "$scratch/m1.log"
done
for engine in photocraft filmcraft vectorcraft effectcraft designcraft pdfcraft; do
  grep -Fx "MOSAIC_M2_NATIVE_PUBLICATION_PASS $engine" "$scratch/m1.log"
done
echo MOSAIC_M2_SIX_NATIVE_PUBLICATION_GATE_PASS
for marker in MOSAIC_M2_PHOTO_SAVE_ACK_PASS MOSAIC_M2_PHOTO_FAILED_OPEN_PRESERVED_PASS MOSAIC_M2_PHOTO_TWO_NATIVE_DOCUMENTS_PASS; do
  grep -Fx "$marker" "$scratch/m1.log"
done
echo MOSAIC_M2_PHOTO_TRANSACTION_GATE_PASS
for engine in vectorcraft filmcraft effectcraft lightcraft designcraft pdfcraft; do
  grep -Fx "MOSAIC_M2_NATIVE_OPEN_PRESERVED_PASS $engine" "$scratch/m1.log"
done
for engine in VECTOR FILM EFFECT PDF; do
  grep -Fx "MOSAIC_M2_${engine}_SAVE_ACK_PASS" "$scratch/m1.log"
done
echo MOSAIC_M2_REMAINING_NATIVE_TRANSACTION_GATE_PASS
for engine in photocraft vectorcraft designcraft pdfcraft; do
  grep -Fx "MOSAIC_M24_NATIVE_TAB_PROJECTION_PASS $engine" "$scratch/m1.log"
done
grep -Fx MOSAIC_M24_FILM_SAVE_AS_ROLLBACK_PASS "$scratch/m1.log"
grep -Fx MOSAIC_M24_DESIGN_SAFE_COPY_PASS "$scratch/m1.log"
echo MOSAIC_M24_NATIVE_DOCUMENT_GATE_PASS
grep -Fx MOSAIC_M1_SEVEN_DOCUMENT_GATE_PASS "$scratch/m1.log"
grep -Fx MOSAIC_M3_PROJECT_HOME_ROUNDTRIP_PASS "$scratch/m1.log"
grep -Fx MOSAIC_M3_PORTABLE_PROJECT_PASS "$scratch/m1/host.log"
grep -Fx MOSAIC_M3_NATIVE_ASSET_EXPORT_PASS "$scratch/m1/photocraft/peer.log"
echo MOSAIC_M3_UNIVERSAL_PROJECT_GATE_PASS
grep -Fx MOSAIC_R12_RUST_SHELL_EXIT_PASS "$scratch/m1.log"
git diff --exit-code -- apps/photocraft apps/filmcraft apps/vectorcraft apps/effectcraft apps/lightcraft apps/designcraft apps/pdfcraft Cargo.lock
timeout 1200s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/runtime" 2>&1 | tee "$scratch/result.log"
for engine in photocraft filmcraft vectorcraft effectcraft lightcraft designcraft pdfcraft; do
  grep -Fx "MOSAIC_R12_WORKSPACE_PASS $engine" "$scratch/result.log"
  grep -Fx "MOSAIC_R12_NATIVE_INPUT_PASS $engine" "$scratch/result.log"
done
grep -Fx MOSAIC_R12_PHOTO_NATIVE_UNDO_REDO_PASS "$scratch/result.log"
grep -Fx MOSAIC_R12_RESIZE_PASS "$scratch/result.log"
grep -Fx MOSAIC_R12_PHOTO_FILM_SWITCH_COMMANDS_PASS "$scratch/result.log"
grep -Fx MOSAIC_R12_PHOTO_FILM_POINTER_MENUS_PASS "$scratch/result.log"
grep -Fx MOSAIC_R12_SEVEN_IN_ONE_RUST_SHELL_PASS "$scratch/result.log"
grep -Fx MOSAIC_R12_RUST_SHELL_EXIT_PASS "$scratch/result.log"
# The first host and peers exited; the second Xvfb and profiles start fresh.
mkdir -p "$scratch/restarted/restart-fixtures"
cp "$scratch/runtime/photocraft/composition.pcraft" "$scratch/runtime/photocraft/photo-pixels.bin" \
  "$scratch/runtime/filmcraft/composition.fcproj" "$scratch/restarted/restart-fixtures/"
timeout 240s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/restarted" --restart-only 2>&1 | tee "$scratch/restart.log"
grep -Fx MOSAIC_R12_FRESH_PROCESS_DOCUMENT_REOPEN_PASS "$scratch/restart.log"
grep -Fx MOSAIC_R12_RUST_SHELL_EXIT_PASS "$scratch/restart.log"
echo MOSAIC_R12_BATCH_GATE_PASS
mkdir "$scratch/lifecycle"
timeout 600s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/lifecycle" --lifecycle-only 2>&1 | tee "$scratch/lifecycle.log"
grep -Fx MOSAIC_R13_REOPEN_AND_LOSS_PASS "$scratch/lifecycle.log"
grep -Fx MOSAIC_R13_SEVEN_CONCURRENT_PASS "$scratch/lifecycle.log"
grep -Fx MOSAIC_R13_LIFECYCLE_PASS "$scratch/lifecycle.log"
for engine in vectorcraft filmcraft effectcraft lightcraft designcraft pdfcraft; do
  grep -Fx "MOSAIC_M24_HOME_INPUT_ISOLATION_PASS $engine" "$scratch/lifecycle.log"
done
echo MOSAIC_M24_NATIVE_FOCUS_GATE_PASS
grep -Fx MOSAIC_R12_RUST_SHELL_EXIT_PASS "$scratch/lifecycle.log"
echo MOSAIC_R13_NATIVE_LIFECYCLE_GATE_PASS
