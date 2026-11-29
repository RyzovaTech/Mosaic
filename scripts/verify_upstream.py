"""Verify vendored source integrity, without executing engine build scripts."""
import json
from pathlib import Path
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
NAMES = {"photocraft", "vectorcraft", "filmcraft", "effectcraft", "lightcraft", "designcraft", "pdfcraft"}

def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()

def require(ok, message):
    if not ok:
        raise SystemExit(message)

def main():
    pins = json.loads((ROOT / "docs/upstream-pins.json").read_text())["sources"]
    require(len(pins) == 7 and {s["name"] for s in pins} == NAMES, "expected seven sources")
    require(not (ROOT / ".gitmodules").exists(), "submodule config remains")
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]
    require(set(workspace["members"]) == {"apps/mosaic", "crates/mosaic-core"}, "root workspace changed")
    require({s["path"] for s in pins} <= set(workspace["exclude"]), "upstream workspace not excluded")
    require(not any(line.startswith("160000 ") for line in git("ls-tree", "-r", "HEAD").splitlines()), "gitlink remains")
    for source in pins:
        name, path = source["name"], source["path"]
        require(path == "apps/" + name, "wrong source path")
        require(git("rev-parse", "HEAD:" + path) == source["tree"], f"initial vendored tree differs: {path}")
        require(not (ROOT / path / ".git").exists(), f"nested repository: {path}")
        for filename in ("Cargo.toml", "LICENSE-MIT", "LICENSE-APACHE", "NOTICE", "README.md"):
            require((ROOT / path / filename).is_file(), f"missing {path}/{filename}")
        manifest = tomllib.loads((ROOT / path / "Cargo.toml").read_text())
        require(manifest["workspace"]["package"]["license"] == source["license"], f"license mismatch: {path}")
        print(f"Exact vendored source: {path} @ {source['tree']}")
    print("Seven complete initial Git trees verified. No submodule checkout required.")

if __name__ == "__main__":
    main()
