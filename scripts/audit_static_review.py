"""Generate review evidence, not a distribution SBOM or legal clearance."""
from collections import defaultdict
import json
from pathlib import Path, PurePosixPath
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
ENGINES = ("photocraft", "vectorcraft", "filmcraft", "effectcraft", "lightcraft", "designcraft", "pdfcraft")
FONT = {".ttf", ".otf", ".woff", ".woff2", ".ttc"}
MEDIA = {".png", ".jpg", ".jpeg", ".gif", ".webp", ".svg", ".ico", ".icns", ".mp4", ".mov", ".wav", ".mp3", ".pdf", ".exr", ".dng", ".raw", ".tif", ".tiff", ".avif", ".bmp"}
BINARY = {".onnx", ".safetensors", ".pt", ".pth", ".tflite", ".gguf", ".bin", ".dylib", ".so", ".dll", ".exe"}

def read_toml(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))

def declarations(data):
    result = {}
    for kind in ("dependencies", "dev-dependencies", "build-dependencies"):
        if kind in data:
            result[kind] = data[kind]
    return result

def main():
    entries = subprocess.check_output(["git", "ls-files", "-z", "--", "apps"], cwd=ROOT)
    tracked = [p.decode("utf-8") for p in entries.split(b"\0") if p]
    registry = defaultdict(set)
    versions = defaultdict(set)
    engines = {}
    for engine in ENGINES:
        prefix = f"apps/{engine}/"
        paths = sorted(p[len(prefix):] for p in tracked if p.startswith(prefix))
        base = ROOT / "apps" / engine
        lock = read_toml(base / "Cargo.lock")["package"]
        for p in lock:
            source = p.get("source", "")
            if source.startswith("registry+"):
                registry[(p["name"], p["version"], source)].add(engine)
                versions[p["name"]].add(p["version"])
        manifests = {}
        assets = {"fonts": [], "media": [], "binary_candidates": [], "notice_candidates": [], "brand_paths": []}
        for rel in paths:
            posix = PurePosixPath(rel)
            suffix = posix.suffix.lower()
            name = posix.name.lower()
            if suffix in FONT:
                assets["fonts"].append(rel)
            if suffix in MEDIA:
                assets["media"].append(rel)
            if suffix in BINARY:
                assets["binary_candidates"].append(rel)
            if name.startswith(("license", "notice", "copying", "ofl", "copyright", "third-party", "third_party", "attribution")) or name == "assets.md":
                assets["notice_candidates"].append(rel)
            if rel.startswith("docs/brand/"):
                assets["brand_paths"].append(rel)
            if name != "cargo.toml":
                continue
            data = read_toml(base / rel)
            manifests[rel] = {
                "package": data.get("package", {}).get("name"),
                "license": data.get("package", {}).get("license"),
                "declared_dependencies": declarations(data),
                "workspace_dependencies": data.get("workspace", {}).get("dependencies", {}),
                "target_dependencies": {k: declarations(v) for k, v in data.get("target", {}).items()},
                "patch": data.get("patch", {}),
                "replace": data.get("replace", {}),
            }
        engines[engine] = {"tracked_paths": len(paths), "lock_packages": lock,
                           "manifest_declarations": manifests, "asset_candidates": assets}
    overlap = {"distinct_registry_tuples": len(registry),
               "shared_by_all_seven": sum(len(v) == 7 for v in registry.values()),
               "shared_by_at_least_two": sum(len(v) >= 2 for v in registry.values()),
               "distinct_registry_names": len(versions),
               "multi_version_registry_names": sum(len(v) > 1 for v in versions.values())}
    result = {"schema": 1, "scope": "Tracked path candidates and Cargo declarations; not runtime reachability or license approval",
              "overlap": overlap, "engines": engines,
              "shared_registry_packages": [{"name": n, "version": v, "source": s, "engines": sorted(es)}
                                            for (n, v, s), es in sorted(registry.items())]}
    out = ROOT / "audit-output" / "static-review.json"
    out.parent.mkdir(exist_ok=True)
    out.write_text(json.dumps(result, indent=2, sort_keys=True, default=str) + "\n", encoding="utf-8")
    print(json.dumps(overlap, sort_keys=True))
    for engine, data in engines.items():
        print(engine, len(data["manifest_declarations"]), "manifests",
              {k: len(v) for k, v in data["asset_candidates"].items()})

if __name__ == "__main__":
    main()
