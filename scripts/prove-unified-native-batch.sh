#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
scratch="$(mktemp -d "$RUNNER_TEMP/mosaic-r12-batch.XXXXXX")"
chmod 700 "$scratch"
trap 'rm -rf -- "$scratch"' EXIT
mkdir "$scratch/bins" "$scratch/runtime" "$scratch/preflight"
cd "$root"
# Same test path for independently verified artifacts or explicit cold fallback.
prebuilt="${MOSAIC_PREBUILT_DIR:-}"
build_or_stage() {
  local target="$1" destination="$2"
  if [[ -n "$prebuilt" ]]; then
    test -f "$prebuilt/$target" && test -x "$prebuilt/$target"
    cp "$prebuilt/$target" "$destination"
  else
    local output="$scratch/build-$target"
    mkdir "$output"
    bash "$root/scripts/build-native-peer.sh" "$target" "$output"
    cp "$output/binary" "$destination"
    rm -rf -- "$output"
  fi
  chmod 700 "$destination"
}
build_or_stage host "$scratch/host"
# Verify the actual Cargo default and staged binary before starting the GUI.
cargo +1.100.0 metadata --no-deps --locked --format-version 1 | python3 -c 'import json,sys; p=next(x for x in json.load(sys.stdin)["packages"] if x["name"]=="mosaic"); assert p["default_run"]=="mosaic-native-composition"; assert any(t["name"]=="mosaic" and "bin" in t["kind"] for t in p["targets"])'
"$scratch/host" --help | grep -F "default native creative workspace"
set +e
env -u MOSAIC_PRIVATE_XVFB -u MOSAIC_BATCH_DIR -u MOSAIC_PEER_BIN_DIR "$scratch/host" > "$scratch/default-refusal.log" 2>&1
refusal=$?
set -e
test "$refusal" = 2
grep -F "Mosaic native launch refused" "$scratch/default-refusal.log"
echo MOSAIC_M13E_DEFAULT_ENTRY_REFUSAL_PASS
export MOSAIC_PRIVATE_XVFB=1 WGPU_BACKEND=vulkan
timeout 120s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/preflight" --chooser-only 2>&1 | tee "$scratch/preflight.log"
grep -Fx MOSAIC_R12_NATIVE_CHOOSER_PREFLIGHT_PASS "$scratch/preflight.log"
for engine in photocraft filmcraft; do
  build_or_stage "$engine" "$scratch/bins/$engine"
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
grep -Fx MOSAIC_M5_NAVIGATOR_ROUTE_FOCUS_PASS "$scratch/native-link.log"
grep -Fx MOSAIC_M5_CONTEXT_STATUS_PASS "$scratch/native-link.log"
echo MOSAIC_M5_NATIVE_INTERACTION_GATE_PASS
grep -Fx MOSAIC_M6_COMMAND_PALETTE_PASS "$scratch/native-link.log"
grep -Fx MOSAIC_M7_NATIVE_SPLIT_GEOMETRY_FOCUS_PASS "$scratch/native-link.log"
grep -Fx MOSAIC_M7_SPLIT_LINK_AND_RETURN_PASS "$scratch/native-link.log"
echo MOSAIC_M7_NATIVE_SPLIT_GATE_PASS
grep -Fx MOSAIC_M8_LINKED_OUTPUT_READINESS_PASS "$scratch/native-link.log"
for engine in vectorcraft effectcraft lightcraft designcraft pdfcraft; do
  build_or_stage "$engine" "$scratch/bins/$engine"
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
grep -Fx MOSAIC_M6_PROJECT_SHELF_PASS "$scratch/m1.log"
echo MOSAIC_M6_SHELF_COMMAND_GATE_PASS
grep -Fx MOSAIC_M8_PACKAGE_OUTPUT_CHECKPOINT_PASS "$scratch/m1.log"
echo MOSAIC_M8_OUTPUT_CHECKPOINT_GATE_PASS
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
grep -Fx MOSAIC_M9_LAZY_STARTUP_PASS "$scratch/lifecycle.log"
grep -Fx MOSAIC_M9_RESOURCE_POLICY_PASS "$scratch/lifecycle.log"
grep -Fx MOSAIC_M12_WELCOME_ICON_LEGAL_PASS "$scratch/lifecycle.log"
grep -Fx MOSAIC_M12_ABOUT_NATIVE_STATE_PASS "$scratch/lifecycle.log"
echo MOSAIC_M12_BRAND_NATIVE_GATE_PASS
echo MOSAIC_M9_RESOURCE_GATE_PASS
for engine in vectorcraft filmcraft effectcraft lightcraft designcraft pdfcraft; do
  grep -Fx "MOSAIC_M24_HOME_INPUT_ISOLATION_PASS $engine" "$scratch/lifecycle.log"
done
echo MOSAIC_M24_NATIVE_FOCUS_GATE_PASS
grep -Fx MOSAIC_R12_RUST_SHELL_EXIT_PASS "$scratch/lifecycle.log"
echo MOSAIC_R13_NATIVE_LIFECYCLE_GATE_PASS
# Same actual eight binaries, installed locally only in private CI scratch.
# No distribution artifact is uploaded. The complete regression gate above
# remains unchanged; this adds a real launch through the staged entrypoint.
mkdir -m 700 "$scratch/qa-binaries" "$scratch/qa-session"
cp "$scratch/host" "$scratch/qa-binaries/host"
for engine in photocraft filmcraft vectorcraft effectcraft lightcraft designcraft pdfcraft; do
  cp "$scratch/bins/$engine" "$scratch/qa-binaries/$engine"
done
commit="$(git rev-parse HEAD)"
python3 scripts/qa_install.py stage --bins "$scratch/qa-binaries" --package "$scratch/qa-install" --commit "$commit" --acknowledge-internal
python3 "$scratch/qa-install/launch.py" check --package "$scratch/qa-install" --commit "$commit" --acknowledge-internal
timeout 360s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/qa-session" --qa-package "$scratch/qa-install" --qa-commit "$commit" 2>&1 | tee "$scratch/qa-install.log"
grep -Fx MOSAIC_M13_INSTALLED_NATIVE_CLOSE_GATE_PASS "$scratch/qa-install.log"
grep -Fx MOSAIC_M13C_SCOPED_PHOTO_PICKER_PASS "$scratch/qa-install.log"
grep -Fx MOSAIC_M13C_PRIVATE_PHOTO_IMPORT_PASS "$scratch/qa-install.log"
grep -Fx MOSAIC_M13C_OS_PHOTO_DIALOG_PASS "$scratch/qa-install.log"
grep -Fx MOSAIC_M13D_ACKNOWLEDGED_PHOTO_CHECKPOINT_LOSS_PASS "$scratch/qa-install.log"
grep -Fx MOSAIC_M13D_EXPLICIT_PHOTO_RECOVERY_PASS "$scratch/qa-install.log"
grep -Fx MOSAIC_M13C_SCOPED_FILM_PICKER_PASS "$scratch/qa-install.log"
grep -Fx MOSAIC_M13C_SCOPED_VECTOR_PICKER_PASS "$scratch/qa-install.log"
grep -Fx MOSAIC_M13C_SCOPED_EFFECTS_PICKER_PASS "$scratch/qa-install.log"
for marker in DESIGN_COPY_PICKER PDF_PICKER LIGHT_CATALOG; do
  grep -Fx "MOSAIC_M13C_SCOPED_${marker}_PASS" "$scratch/qa-install.log"
done
for engine in vectorcraft designcraft pdfcraft; do
  grep -Fx "MOSAIC_M13B_INSTALLED_DOCUMENT_CLOSE_PASS $engine" "$scratch/qa-install.log"
done
for engine in filmcraft effectcraft; do
  grep -Fx "MOSAIC_M13B_INSTALLED_PROJECT_CLOSE_PASS $engine" "$scratch/qa-install.log"
done
grep -Fx "MOSAIC_M13B_INSTALLED_CATALOG_CLOSE_PASS lightcraft" "$scratch/qa-install.log"
grep -Fx MOSAIC_M13_LOCAL_LAUNCH_ADMITTED "$scratch/qa-session/host.log"
grep -Fx "MOSAIC_M13E_NATIVE_ENTRY default-installed" "$scratch/qa-session/host.log"
echo MOSAIC_M13E_DEFAULT_INSTALLED_NATIVE_PASS
echo MOSAIC_M13_INTERNAL_INSTALL_GATE_PASS
# Separate actual host crash and fresh installed restart. The old session
# is never relaunched; the operator explicitly admits its saved checkpoint.
mkdir -m 700 "$scratch/qa-host-crash" "$scratch/qa-host-restart"
timeout 180s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/qa-host-crash" --qa-package "$scratch/qa-install" --qa-commit "$commit" --host-crash-source 2>&1 | tee "$scratch/qa-host-crash.log"
grep -Fx MOSAIC_M13D_ACTUAL_HOST_CRASH_PASS "$scratch/qa-host-crash.log"
timeout 180s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/qa-host-restart" --qa-package "$scratch/qa-install" --qa-commit "$commit" --host-crash-recover "$scratch/qa-host-crash" 2>&1 | tee "$scratch/qa-host-restart.log"
grep -Fx MOSAIC_M13D_RESTART_CHECKPOINT_ADMITTED "$scratch/qa-host-restart/host.log"
grep -Fx MOSAIC_M13D_HOST_RESTART_RECOVERY_PASS "$scratch/qa-host-restart.log"

# D.4.1: actual saved Film project recovery, separate private session.
mkdir -m 700 "$scratch/qa-film-recovery"
timeout 180s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/qa-film-recovery" --qa-package "$scratch/qa-install" --qa-commit "$commit" --film-recovery 2>&1 | tee "$scratch/qa-film-recovery.log"
grep -Fx MOSAIC_M13D_FILM_SAVED_RECOVERY_PASS "$scratch/qa-film-recovery.log"

# D.4.2–D.4.6: independent installed recovery gates for all remaining engines.
for engine in vectorcraft effectcraft designcraft pdfcraft lightcraft; do
  mkdir -m 700 "$scratch/qa-recovery-$engine"
  timeout 180s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/qa-recovery-$engine" --qa-package "$scratch/qa-install" --qa-commit "$commit" --remaining-recovery "$engine" 2>&1 | tee "$scratch/qa-recovery-$engine.log"
  grep -Fx "MOSAIC_M13D_SAVED_RECOVERY_PASS $engine" "$scratch/qa-recovery-$engine.log"
done

# D.5.1 explicit unsaved Photo draft protection, real dirty peer crash.
mkdir -m 700 "$scratch/qa-photo-draft"
timeout 180s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/qa-photo-draft" --qa-package "$scratch/qa-install" --qa-commit "$commit" --photo-draft 2>&1 | tee "$scratch/qa-photo-draft.log"
grep -Fx MOSAIC_M13D_EXPLICIT_UNSAVED_PHOTO_DRAFT_PASS "$scratch/qa-photo-draft.log"

# D.5.2: native dirty draft recovery, separately from normal saved gates.
for engine in designcraft pdfcraft vectorcraft effectcraft; do
  mkdir -m 700 "$scratch/qa-draft-$engine"
  timeout 180s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/qa-draft-$engine" --qa-package "$scratch/qa-install" --qa-commit "$commit" --remaining-recovery "$engine" --draft-recovery 2>&1 | tee "$scratch/qa-draft-$engine.log"
  grep -Fx "MOSAIC_M13D_UNSAVED_DRAFT_PASS $engine" "$scratch/qa-draft-$engine.log"
done

# D.5.4: independent Film dirty draft and Light native journal replay.
mkdir -m 700 "$scratch/qa-film-draft" "$scratch/qa-light-journal"
timeout 180s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/qa-film-draft" --qa-package "$scratch/qa-install" --qa-commit "$commit" --film-recovery --draft-recovery 2>&1 | tee "$scratch/qa-film-draft.log"
grep -Fx MOSAIC_M13D_FILM_UNSAVED_DRAFT_PASS "$scratch/qa-film-draft.log"
timeout 180s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/qa-light-journal" --qa-package "$scratch/qa-install" --qa-commit "$commit" --remaining-recovery lightcraft --draft-recovery 2>&1 | tee "$scratch/qa-light-journal.log"
grep -Fx "MOSAIC_M13D_CATALOG_JOURNAL_PASS lightcraft" "$scratch/qa-light-journal.log"

# D.6: automatic opt-in capture through actual installed host, separately from
# all explicit recovery gates. No direct driver request to trigger capture.
for engine in photocraft filmcraft vectorcraft effectcraft designcraft pdfcraft lightcraft; do
  mkdir -m 700 "$scratch/qa-auto-$engine"
  case "$engine" in
    photocraft) mode=(--photo-draft);;
    filmcraft) mode=(--film-recovery --draft-recovery);;
    *) mode=(--remaining-recovery "$engine" --draft-recovery);;
  esac
  timeout 180s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/qa-auto-$engine" --qa-package "$scratch/qa-install" --qa-commit "$commit" "${mode[@]}" --auto-draft 2>&1 | tee "$scratch/qa-auto-$engine.log"
  grep -Fx "MOSAIC_M13D_AUTO_DRAFT_PASS $engine" "$scratch/qa-auto-$engine.log"
done

# D.7.1: actual dirty host + editor process group loss and new installed session.
mkdir -m 700 "$scratch/qa-host-draft-crash" "$scratch/qa-host-draft-restart"
timeout 180s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/qa-host-draft-crash" --qa-package "$scratch/qa-install" --qa-commit "$commit" --host-crash-source --host-crash-draft 2>&1 | tee "$scratch/qa-host-draft-crash.log"
grep -Fx MOSAIC_M13D_ACTUAL_DIRTY_HOST_CRASH_PASS "$scratch/qa-host-draft-crash.log"
timeout 180s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$scratch/qa-host-draft-restart" --qa-package "$scratch/qa-install" --qa-commit "$commit" --host-crash-recover "$scratch/qa-host-draft-crash" --host-crash-draft 2>&1 | tee "$scratch/qa-host-draft-restart.log"
grep -Fx MOSAIC_M13D_RESTART_DRAFT_ADMITTED "$scratch/qa-host-draft-restart/host.log"
grep -Fx MOSAIC_M13D_HOST_RESTART_DRAFT_PASS "$scratch/qa-host-draft-restart.log"

# D.7.2: all remaining engines, separately crashed and recovered installed hosts.
for engine in filmcraft vectorcraft effectcraft designcraft pdfcraft lightcraft; do
  old="$scratch/qa-host-draft-$engine-old"; new="$scratch/qa-host-draft-$engine-new"
  mkdir -m 700 "$old" "$new"
  timeout 180s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$old" --qa-package "$scratch/qa-install" --qa-commit "$commit" --host-crash-source --host-crash-draft --host-draft-engine "$engine" 2>&1 | tee "$old.log"
  grep -Fx "MOSAIC_M13D_NATIVE_HOST_DRAFT_CRASH_PASS $engine" "$old.log"
  timeout 180s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" /usr/bin/python3 "$root/integration/native-composition/batch-driver.py" "$scratch/host" "$scratch/bins" "$new" --qa-package "$scratch/qa-install" --qa-commit "$commit" --host-crash-recover "$old" --host-crash-draft --host-draft-engine "$engine" 2>&1 | tee "$new.log"
  grep -Fx "MOSAIC_M13D_NATIVE_HOST_DRAFT_RESTART_PASS $engine" "$new.log"
done

# E.2: independently managed, isolated X11 display. Existing bare-Xvfb gates remain unchanged.
mkdir -m 700 "$scratch/qa-managed-x11"
timeout 300s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" bash -c '
  openbox --sm-disable > "$4/openbox.log" 2>&1 &
  wm=$!
  trap "kill $wm 2>/dev/null || true" EXIT
  /usr/bin/python3 "$1/integration/native-composition/batch-driver.py" "$2/host" "$2/bins" "$4" --qa-package "$2/qa-install" --qa-commit "$3" --managed-x11
' _ "$root" "$scratch" "$commit" "$scratch/qa-managed-x11" 2>&1 | tee "$scratch/qa-managed-x11.log"
grep -Fx MOSAIC_M13E_MANAGED_X11_ADMITTED "$scratch/qa-managed-x11/host.log"
grep -Fx MOSAIC_M13E_MANAGED_X11_NATIVE_PASS "$scratch/qa-managed-x11.log"

# E.3.1: actual X11 clipboard and keyboard filename, separate managed session.
mkdir -m 700 "$scratch/qa-clipboard-text"
timeout 240s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" bash -c '
  openbox --sm-disable > "$4/openbox.log" 2>&1 &
  wm=$!
  trap "kill $wm 2>/dev/null || true" EXIT
  /usr/bin/python3 "$1/integration/native-composition/batch-driver.py" "$2/host" "$2/bins" "$4" --qa-package "$2/qa-install" --qa-commit "$3" --managed-x11 --clipboard-text
' _ "$root" "$scratch" "$commit" "$scratch/qa-clipboard-text" 2>&1 | tee "$scratch/qa-clipboard-text.log"
grep -Fx MOSAIC_M13E_CLIPBOARD_KEYBOARD_PASS "$scratch/qa-clipboard-text.log"

# E.3.2: native Design original canvas clipboard and crash recovery.
mkdir -m 700 "$scratch/qa-native-editor-clipboard"
timeout 300s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" bash -c '
  openbox --sm-disable > "$4/openbox.log" 2>&1 &
  wm=$!
  trap "kill $wm 2>/dev/null || true" EXIT
  /usr/bin/python3 "$1/integration/native-composition/batch-driver.py" "$2/host" "$2/bins" "$4" --qa-package "$2/qa-install" --qa-commit "$3" --managed-x11 --native-editor-clipboard
' _ "$root" "$scratch" "$commit" "$scratch/qa-native-editor-clipboard" 2>&1 | tee "$scratch/qa-native-editor-clipboard.log"
grep -Fx MOSAIC_M13E_NATIVE_DESIGN_CLIPBOARD_PASS "$scratch/qa-native-editor-clipboard.log"
