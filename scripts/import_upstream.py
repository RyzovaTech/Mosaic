"""One-time exact Git tree import. Never executes upstream code or rewrites history."""
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
PINS = json.loads((ROOT / "docs/upstream-pins.json").read_text())["sources"]
BRANCH = "phase-2a1/full-source-independence"

def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()

def run(*args):
    subprocess.run(["git", *args], cwd=ROOT, check=True)

def require(ok, message):
    if not ok:
        raise SystemExit(message)

def main():
    require(os.environ.get("GITHUB_REF") == "refs/heads/" + BRANCH, "wrong import branch")
    require(git("branch", "--show-current") == BRANCH, "checkout must be on import branch")
    require(not git("status", "--porcelain"), "checkout must be clean")
    if not (ROOT / ".gitmodules").exists():
        print("Submodule migration already performed; no import needed.")
        return
    for source in PINS:
        path = source["path"]
        require(git("ls-tree", "HEAD", "--", path).split("\t")[0] == f'160000 commit {source["commit"]}', f"unexpected original gitlink: {path}")
        require(source["url"] == f'https://github.com/storytold/{source["name"]}.git', "unexpected source URL")
    # Fetch and verify all pinned trees before changing the index.
    for source in PINS:
        run("fetch", "--no-tags", "--depth=1", "--no-recurse-submodules", source["url"], source["commit"])
        require(git("rev-parse", "FETCH_HEAD") == source["commit"], "wrong source commit")
        require(git("rev-parse", source["commit"] + "^{tree}") == source["tree"], "wrong upstream tree")
        require(not any(line.startswith("160000 ") for line in git("ls-tree", "-r", source["tree"]).splitlines()), "nested submodule requires separate review")
    for source in PINS:
        path = source["path"]
        run("rm", "--cached", "--", path)
        run("read-tree", "--prefix=" + path + "/", source["tree"])
    run("rm", "--", ".gitmodules")
    tree = git("write-tree")
    for source in PINS:
        require(git("rev-parse", tree + ":" + source["path"]) == source["tree"], f'non-identical imported tree: {source["path"]}')
        print(f'Exact imported tree: {source["path"]} {source["tree"]}', flush=True)
    # Preserve ordinary Git blobs byte-for-byte (including binary assets).
    # LFS pointers are not self-contained source assets; do not claim completeness if found.
    result = subprocess.run(["git", "grep", "--cached", "-l", "-F", "-e", "version https://git-lfs.github.com/spec/v1", "--", *[s["path"] for s in PINS]], cwd=ROOT, text=True, capture_output=True)
    require(result.returncode in (0, 1), "LFS scan failed")
    require(result.returncode == 1, "Possible Git LFS pointer files require explicit asset review: " + result.stdout)
    run("-c", "user.name=Mosaic source import", "-c", "user.email=41898282+github-actions[bot]@users.noreply.github.com", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "commit", "-m", "Phase 2A.1: vendor exact source trees of all seven Craft engines")
    # Fast-forward push only; no force. Existing main is never touched.
    run("push", "origin", "HEAD:refs/heads/" + BRANCH)

if __name__ == "__main__":
    main()
