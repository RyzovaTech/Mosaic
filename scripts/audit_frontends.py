#!/usr/bin/env python3
"""Check the audited source seams, not actual UI embedding or legal clearance."""
import json
import pathlib
import re
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[1]
inventory = json.loads((ROOT / "docs/frontend-audit.json").read_text())
expected = {"photocraft", "vectorcraft", "filmcraft", "effectcraft", "lightcraft", "designcraft", "pdfcraft"}
assert inventory["schema"] == 1
assert len(inventory["engines"]) == 7
assert {e["engine"] for e in inventory["engines"]} == expected
shell = tomllib.loads((ROOT / "apps/mosaic/Cargo.toml").read_text())
assert shell["dependencies"]["eframe"] == inventory["mosaic_eframe"]
for e in inventory["engines"]:
    base = ROOT / "apps" / e["engine"]
    manifest = tomllib.loads((base / "Cargo.toml").read_text())
    deps = manifest["workspace"]["dependencies"]
    for pkg in ("egui", "eframe"):
        declared = deps[pkg]
        assert (declared["version"] if isinstance(declared, dict) else declared) == "0.37", (e["engine"], pkg)
    # Source-specific patch tables can have different names. Inspect declaration lines,
    # not an assumed patch key; require the exact reviewed fork revision.
    raw = (base / "Cargo.toml").read_text()
    for pkg, rev in (("egui", e["egui_rev"]), ("eframe", e["egui_rev"]), ("winit", e["winit_rev"])):
        assert any(re.match(rf"^{pkg}\s*=", line) and f'rev = "{rev}"' in line for line in raw.splitlines()), (e["engine"], pkg, rev)
    frontend = tomllib.loads((base / e["frontend"]).read_text())
    assert frontend["package"]["name"] == e["engine"] + "-ui-egui"
    lib = (base / "crates/ui-egui/src/lib.rs").read_text()
    assert f"pub struct {e['app']}" in lib
    entry = (base / e["entry"]).read_text()
    for marker in e["markers"]:
        assert marker in entry, (e["engine"], marker)
    desktop = (base / e["desktop"]).read_text()
    assert "run_native" in desktop and e["app"] + "::" in desktop
    notice = (base / e["notice"]).read_text()
    assert "MIT License or the Apache License" in notice and "not open source" in notice
    for path in ("LICENSE-MIT", "LICENSE-APACHE", e["brand_license"]):
        assert (base / path).is_file(), (e["engine"], path)
    print(f"FRONTEND_AUDIT_PASS {e['engine']} {e['app']} egui={e['egui_rev'][:8]} winit={e['winit_rev'][:8]}")
print("MOSAIC_FRONTEND_INVENTORY_PASS 7 original frontends; static evidence only")
