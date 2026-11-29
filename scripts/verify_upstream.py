"""Verify Phase 2A gitlinks and independent source checkouts without executing upstream code."""
import configparser
from pathlib import Path
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
NAMES = ("photocraft", "vectorcraft", "filmcraft", "effectcraft", "lightcraft", "designcraft", "pdfcraft")
PATHS = {f"apps/{name}" for name in NAMES}

def git(*args, cwd=ROOT):
    return subprocess.check_output(["git", *args], cwd=cwd, text=True).strip()

def require(condition, message):
    if not condition:
        raise SystemExit(message)

def main():
    config = configparser.ConfigParser(interpolation=None)
    config.read(ROOT / ".gitmodules", encoding="utf-8")
    require(set(config.sections()) == {f'submodule "{p}"' for p in PATHS}, "unexpected submodule configuration")
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]
    require(PATHS <= set(workspace["exclude"]), "upstream workspace must be excluded")
    require(set(workspace["members"]) == {"apps/mosaic", "crates/mosaic-core"}, "unexpected root Cargo members")
    entries = {}
    for row in git("ls-tree", "-r", "HEAD").splitlines():
        metadata, path = row.split("\t", 1)
        mode, kind, sha = metadata.split()
        if mode == "160000":
            require(kind == "commit", f"invalid gitlink: {path}")
            entries[path] = sha
    require(set(entries) == PATHS, "expected exactly seven upstream gitlinks")
    for name in NAMES:
        path = f"apps/{name}"
        section = config[f'submodule "{path}"']
        require(section["path"] == path, f"wrong path: {path}")
        require(section["url"] == f"https://github.com/storytold/{name}.git", f"wrong upstream URL: {path}")
        folder = ROOT / path
        require((folder / ".git").exists(), f"uninitialized submodule: {path}")
        require(git("rev-parse", "HEAD", cwd=folder) == entries[path], f"pin mismatch: {path}")
        require(not git("status", "--porcelain", "--untracked-files=no", cwd=folder), f"modified upstream tracked files: {path}")
        for filename in ("Cargo.toml", "LICENSE-MIT", "LICENSE-APACHE", "NOTICE", "README.md"):
            require((folder / filename).is_file(), f"missing {path}/{filename}")
        manifest = tomllib.loads((folder / "Cargo.toml").read_text())
        require(manifest["workspace"]["package"]["license"] == "MIT OR Apache-2.0", f"unexpected license declaration: {path}")
        require(manifest["workspace"]["package"]["rust-version"] == "1.95", f"unexpected toolchain declaration: {path}")
        print(f"Verified {path} @ {entries[path]}")
    print("Verified seven independent pinned source environments.")

if __name__ == "__main__":
    main()
