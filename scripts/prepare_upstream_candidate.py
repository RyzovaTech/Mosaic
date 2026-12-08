#!/usr/bin/env python3
"""Prepare one exact upstream tree as an unreferenced local candidate commit.
No branch movement, checkout, push, tag, merge, engine execution or release.
Run from a clean trusted clone after reviewing upstream commit/tree and rights.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import tomllib
from release_candidate import ROOT, git, sha, read_pins, require, ENGINES

def run_git(*args, env=None, input=None):
    return subprocess.check_output(["git", *args], cwd=ROOT, env=env, input=input).decode().strip()

def validate_tree(commit, tree, license_name):
    require(run_git("rev-parse", commit + "^{tree}") == tree, "upstream commit/tree mismatch")
    require(not any(l.startswith("160000 ") for l in run_git("ls-tree", "-r", tree).splitlines()), "nested gitlink refused")
    for name in ("Cargo.toml", "Cargo.lock", "LICENSE-MIT", "LICENSE-APACHE", "NOTICE", "README.md"):
        require(run_git("cat-file", "-t", f"{tree}:{name}") == "blob", "missing required upstream file " + name)
    manifest = tomllib.loads(run_git("show", tree + ":Cargo.toml"))
    require(manifest["workspace"]["package"]["license"] == license_name, "license changed: manual review required")
    result = subprocess.run(["git", "grep", "-l", "-F", "-e", "version https://git-lfs.github.com/spec/v1", tree, "--"],
                            cwd=ROOT, capture_output=True, text=True)
    require(result.returncode == 1, "possible LFS pointer or scan failure; review required")

def prepare_tree(base, pin, pins, new_commit, new_tree):
    # Temporary index, never the real index or checkout. Only the selected
    # engine tree and pin inventory are replaced in the new Git tree.
    path = pin["path"]
    with tempfile.TemporaryDirectory(prefix="mosaic-upstream-index-") as tmp:
        env = dict(os.environ, GIT_INDEX_FILE=str(Path(tmp) / "index"))
        run_git("read-tree", base, env=env)
        run_git("rm", "-r", "-f", "--cached", "--", path, env=env)
        run_git("read-tree", "--prefix=" + path + "/", new_tree, env=env)
        rows = [dict(s, commit=new_commit, tree=new_tree) if s["name"] == pin["name"] else s for s in pins]
        blob = run_git("hash-object", "-w", "--stdin", input=(json.dumps({"schema":1,"sources":rows}, indent=2)+"\n").encode())
        run_git("update-index", "--add", "--cacheinfo", f"100644,{blob},docs/upstream-pins.json", env=env)
        result = sha(run_git("write-tree", env=env))
    require(run_git("rev-parse", result + ":" + path) == new_tree, "candidate subtree mismatch")
    changed = run_git("diff-tree", "--no-commit-id", "--name-only", "-r", base, result).splitlines()
    require("docs/upstream-pins.json" in changed and all(p == "docs/upstream-pins.json" or p.startswith(path + "/") for p in changed),
            "unexpected candidate changes")
    return result

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--base", required=True)
    p.add_argument("--engine", required=True, choices=ENGINES)
    p.add_argument("--commit", required=True)
    p.add_argument("--tree", required=True)
    args = p.parse_args()
    base, commit, tree = map(sha, (args.base, args.commit, args.tree))
    require(git("rev-parse", "HEAD") == base and not git("status", "--porcelain"), "clean exact base checkout required")
    pins = read_pins(base)
    pin = next(s for s in pins if s["name"] == args.engine)
    require(commit != pin["commit"], "already pinned")
    # Explicit exact commit only, never track moving HEAD for import.
    subprocess.run(["git", "fetch", "--no-tags", "--no-recurse-submodules", "--no-write-fetch-head", pin["url"], commit],
                   cwd=ROOT, check=True)
    require(run_git("rev-parse", commit + "^{commit}") == commit, "wrong fetched object")
    validate_tree(commit, tree, pin["license"])
    candidate_tree = prepare_tree(base, pin, pins, commit, tree)
    candidate_commit = sha(run_git("-c", "commit.gpgsign=false", "commit-tree", candidate_tree, "-p", base,
                                   "-m", f"Candidate: update {args.engine} to {commit}"))
    require(git("rev-parse", "HEAD") == base and not git("status", "--porcelain"), "original checkout changed")
    print("Unreferenced candidate commit:", candidate_commit)
    print("Inspect diff, license/assets, dependency and frontend audits before creating a phase-upstream/ branch.")
    print("No branch, tag, release, merge or push performed.")
if __name__ == "__main__":
    main()
