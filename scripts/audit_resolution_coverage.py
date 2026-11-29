"""Compare Cargo resolution scopes; emit evidence, never legal approval."""
import argparse
from collections import Counter
import json
from pathlib import Path
import tomllib

ROOT = Path(__file__).resolve().parents[1]
ENGINES = ("photocraft", "vectorcraft", "filmcraft", "effectcraft", "lightcraft", "designcraft", "pdfcraft", "mosaic-shell")

def key(p):
    return (p["name"], p["version"], p.get("source") or "")

def read_metadata(path, root):
    data = json.loads(path.read_text(encoding="utf-8"))
    if Path(data["workspace_root"]).resolve() != root.resolve():
        raise ValueError("metadata from wrong workspace")
    packages = {key(p): p for p in data["packages"]}
    if len(packages) != len(data["packages"]):
        raise ValueError("duplicate package identity in metadata")
    return packages

def license_summary(packages):
    return dict(sorted(Counter(p.get("license") or "UNDECLARED" for p in packages.values()).items()))

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--engine", required=True, choices=ENGINES)
    parser.add_argument("--default", required=True, type=Path)
    parser.add_argument("--all-features", required=True, type=Path)
    parser.add_argument("--offline", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    root = ROOT if args.engine == "mosaic-shell" else ROOT / "apps" / args.engine
    lock = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf-8"))["package"]
    locked = {key(p) for p in lock}
    default = read_metadata(args.default, root)
    expanded = read_metadata(args.all_features, root)
    offline = read_metadata(args.offline, root)
    if set(offline) != set(expanded):
        raise SystemExit("offline all-feature resolution differs from online")
    missing_default = locked - set(default)
    missing_expanded = locked - set(expanded)
    report = {
        "engine": args.engine,
        "scope": "Cargo metadata only; offline warm-cache resolution, not offline build or license clearance",
        "locked": len(locked),
        "default": len(default),
        "all_features": len(expanded),
        "unmatched_default": sorted(missing_default),
        "unmatched_all_features": sorted(missing_expanded),
        "recovered_by_all_features": sorted(missing_default & set(expanded)),
        "default_not_in_lock": sorted(set(default) - locked),
        "all_features_not_in_lock": sorted(set(expanded) - locked),
        "license_expressions_all_features": license_summary(expanded),
        "offline_matches": True,
        "lock_provenance": "generated in this job; not committed" if args.engine == "mosaic-shell" else "original committed lock",
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("COVERAGE", json.dumps({k: v for k, v in report.items() if k not in ("unmatched_default", "recovered_by_all_features")}, sort_keys=True))
    print("DEFAULT_UNMATCHED", json.dumps(report["unmatched_default"]))
    print("RECOVERED", json.dumps(report["recovered_by_all_features"]))
    if report["default_not_in_lock"] or report["all_features_not_in_lock"]:
        raise SystemExit("resolved package not present in locked inventory")

if __name__ == "__main__":
    main()
