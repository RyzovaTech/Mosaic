#!/usr/bin/env python3
"""Verify current legal evidence and refuse distribution while unresolved.
Static source inventory only; never grant rights or publish anything.
"""
import argparse
import json
from pathlib import Path
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
ENGINES = ("photocraft","vectorcraft","filmcraft","effectcraft","lightcraft","designcraft","pdfcraft")
REQUIRED = {"LICENSE-APACHE","LICENSE-MIT","NOTICE","docs/brand/LICENSE-brand.txt","assets/app-icon/LICENSE.txt"}
GATES = {"brand_permission","public_source_exposure","asset_rights","dependency_license_obligations",
         "artifact_sbom","distribution_notice_bundle","founder_release_approval"}

def require(ok, message):
    if not ok:
        raise ValueError(message)
def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()
def text(path):
    return (ROOT/path).read_text(encoding="utf-8")
def verify(review, pins, lookup, read=text):
    require(review["schema"] == 1 and review["mosaic_owned_code_license"] == "Apache-2.0", "invalid legal inventory")
    require(review["distribution_status"] == "blocked" and set(review["clearance"]) == GATES, "legal approval requires a reviewed policy change")
    require(all(value != "cleared" for value in review["clearance"].values()), "this baseline does not adjudicate clearance")
    rows=review["source_inventory"]
    require(len(rows)==7 and {r["engine"] for r in rows}==set(ENGINES),"incomplete legal inventory")
    require(len(pins)==7 and {p["name"] for p in pins}==set(ENGINES),"incomplete source pins")
    indexed={p["name"]:p for p in pins}
    for r in rows:
        name=r["engine"]; prefix="apps/"+name+"/"
        require(r["source_tree"]==indexed[name]["tree"]==lookup(prefix.rstrip("/")), "source changed; re-review legal evidence: "+name)
        require(set(r["required_notices"])==REQUIRED,"missing mandatory notices")
        for path,blob in r["required_notices"].items():
            require(lookup(prefix+path)==blob, "notice changed: "+prefix+path)
        brand=read(prefix+"docs/brand/LICENSE-brand.txt")
        require("NOT open source" in brand and "remove the ArtCraft Marks" in brand and "prior written permission" in brand,"brand terms require review")
        icon=read(prefix+"assets/app-icon/LICENSE.txt")
        require("Apache License, Version 2.0" in icon and "MIT license" in icon,"icon terms require review")
        require(r["brand_review"]=="restricted-unresolved","brand clearance not established")
        require(bool(r["restricted_brand_files"]),"missing restricted brand inventory")
        for f in r["restricted_brand_files"]:
            require(f["path"].startswith("docs/brand/") and lookup(prefix+f["path"])==f["blob"],"brand inventory changed")
    expected={"Cargo.lock", *("apps/"+n+"/Cargo.lock" for n in ENGINES)}
    require(set(review["locked_dependency_blobs"])==expected,"missing dependency lock evidence")
    for path,blob in review["locked_dependency_blobs"].items():
        require(lookup(path)==blob,"lock changed; re-review dependencies: "+path)
    return rows

def distribution_blockers(review):
    return [f"{key}: {value}" for key,value in sorted(review["clearance"].items())]

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--distribution",action="store_true",help="fail closed: no authorized public release at this baseline")
    args=p.parse_args()
    review=json.loads(text("docs/legal-review.json"))
    pins=json.loads(text("docs/upstream-pins.json"))["sources"]
    # Reject a modified tracked checkout, so a Git blob cannot vouch for
    # different bytes on disk. CI uses clean immutable source snapshots.
    subprocess.run(["git","diff","--quiet","HEAD","--"],cwd=ROOT,check=True)
    lookup=lambda path: git("rev-parse","HEAD:"+path)
    rows=verify(review,pins,lookup)
    license=text("LICENSE")
    require("Version 2.0, January 2004" in license and "END OF TERMS AND CONDITIONS" in license and len(license)>10000,"missing full Apache license")
    require(license==text("apps/photocraft/LICENSE-APACHE"),"Apache license text changed; review required")
    require("No affiliation," in text("NOTICE") and "Third-party dependencies and assets" in text("NOTICE"),"missing notice boundary")
    root=tomllib.loads(text("Cargo.toml"))
    require(root["workspace"]["package"]["license"]=="Apache-2.0","workspace license mismatch")
    for path in ("apps/mosaic/Cargo.toml","crates/mosaic-core/Cargo.toml"):
        package=tomllib.loads(text(path))["package"]
        require(package["license"]=={"workspace":True} and package["publish"] is False,"Mosaic crate license/publication mismatch")
    print(f"MOSAIC_M11_NOTICE_INVENTORY_PASS {len(rows)}")
    print("MOSAIC_M11_DISTRIBUTION_BLOCKED")
    for reason in distribution_blockers(review):print(reason)
    if args.distribution:
        raise SystemExit("Distribution is not authorized; source audit is not clearance.")
if __name__=="__main__":
    main()
