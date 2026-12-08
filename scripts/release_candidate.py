#!/usr/bin/env python3
"""Read-only release evidence; never publish, tag, deploy or approve a release."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tomllib
import urllib.request
import urllib.error

ROOT = Path(__file__).resolve().parents[1]
REPO = "RyzovaTech/Mosaic"
ENGINES = ("photocraft", "vectorcraft", "filmcraft", "effectcraft", "lightcraft", "designcraft", "pdfcraft")
SHA = re.compile(r"[0-9a-f]{40}")
TARGETS = ("host", *ENGINES)
WORKFLOWS = {
    ".github/workflows/ci.yml": {"Shell Rust 1.88.0": ("Verify locked shell workspace",),
                               "Shell Rust 1.100.0": ("Verify locked shell workspace",)},
    ".github/workflows/upstream-sources.yml": {"verify-source-pins": ("Verify complete initial vendored trees",)},
    ".github/workflows/unified-native-batch.yml": {
        **{f"Native build ({t})": ("Verify binary provenance and stage for this run",) for t in TARGETS},
        "seven-native-workspaces": ("Verify all eight artifacts for this exact run",
                                   "Exercise all existing native regression gates", "Original source audit"),
    },
}
def require(ok, message):
    if not ok:
        raise ValueError(message)

def sha(value):
    require(isinstance(value, str) and SHA.fullmatch(value), "exact lowercase Git SHA required")
    return value

def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()

def read_pins(commit):
    data = json.loads(git("show", sha(commit) + ":docs/upstream-pins.json"))
    rows = data.get("sources", [])
    require(data.get("schema") == 1 and len(rows) == 7 and {s["name"] for s in rows} == set(ENGINES), "invalid pin inventory")
    for s in rows:
        name = s["name"]
        require(s["path"] == f"apps/{name}" and s["url"] == f"https://github.com/storytold/{name}.git", "unexpected upstream source")
        sha(s["commit"]); sha(s["tree"])
        require(s["license"] == "MIT OR Apache-2.0", "review license before changing pins")
        require(git("rev-parse", commit + ":" + s["path"]) == s["tree"], "vendored tree mismatch: " + name)
    return rows

def api(path):
    # Fixed GitHub API origin, GET only. Never forward token to redirects.
    require(path.startswith("/repos/") and not any(c in path for c in ("\r", "\n", " ")), "invalid API path")
    class NoRedirect(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, req, fp, code, msg, headers, newurl):
            return None
    headers = {"Accept": "application/vnd.github+json", "X-GitHub-Api-Version": "2022-11-28",
               "User-Agent": "Mosaic-release-evidence"}
    token = os.environ.get("GITHUB_TOKEN")
    if token:
        headers["Authorization"] = "Bearer " + token
    request = urllib.request.Request("https://api.github.com" + path, headers=headers)
    with urllib.request.build_opener(NoRedirect).open(request, timeout=30) as response:
        raw = response.read(16 * 1024 * 1024 + 1)
    require(len(raw) <= 16 * 1024 * 1024, "oversized API response")
    return json.loads(raw)

def upstream_inventory(pins, fetch=api):
    rows = []
    for pin in pins:
        name = pin["name"]
        try:
            data = fetch(f"/repos/storytold/{name}/commits/HEAD")
            head, tree = sha(data["sha"]), sha(data["commit"]["tree"]["sha"])
            state = "same" if head == pin["commit"] and tree == pin["tree"] else "changed"
            rows.append({"engine": name, "pinned_commit": pin["commit"], "pinned_tree": pin["tree"],
                         "observed_commit": head, "observed_tree": tree, "state": state})
        except (OSError, ValueError, KeyError, TypeError) as exc:
            rows.append({"engine": name, "pinned_commit": pin["commit"], "state": "unknown",
                         "error_type": type(exc).__name__})
    return rows

def verified_jobs(jobs, expected):
    require(len(jobs) == len(expected) and {j["name"] for j in jobs} == set(expected), "missing, duplicate or unexpected job")
    for j in jobs:
        require(j.get("status") == "completed" and j.get("conclusion") == "success", "job not successful: " + j["name"])
        steps = j.get("steps", [])
        for name in expected[j["name"]]:
            matches = [s for s in steps if s.get("name") == name]
            require(len(matches) == 1 and matches[0].get("conclusion") == "success", "required step not successful: " + name)

def ci_evidence(commit, fetch=api):
    commit = sha(commit)
    prefix = f"/repos/{REPO}/actions"
    data = fetch(f"{prefix}/runs?head_sha={commit}&per_page=100")
    require(data.get("total_count", 101) <= 100, "too many runs; inspect manually")
    runs = data["workflow_runs"]
    receipts = []
    for path, expected in WORKFLOWS.items():
        eligible = [r for r in runs if r.get("head_sha") == commit and r.get("path") == path
                    and r.get("head_repository", {}).get("full_name") == REPO
                    and r.get("event") in ("push", "workflow_dispatch", "pull_request")]
        require(eligible, "no exact-commit run for " + path)
        # Most recent run, not a cherry-picked previous success. Native workflow
        # may only be trusted push/dispatch; no fork or synthetic PR artifacts.
        run = max(eligible, key=lambda r: r["id"])
        require(run.get("status") == "completed" and run.get("conclusion") == "success", "latest run not successful: " + path)
        if path.endswith("unified-native-batch.yml"):
            require(run["event"] in ("push", "workflow_dispatch"), "untrusted native run event")
        jobs = fetch(f"{prefix}/runs/{int(run['id'])}/jobs?filter=latest&per_page=100")
        require(jobs.get("total_count") == len(expected), "incomplete job inventory")
        verified_jobs(jobs["jobs"], expected)
        require(all(j.get("head_sha", commit) == commit for j in jobs["jobs"]), "job commit mismatch")
        receipts.append({"workflow": path, "run_id": run["id"], "run_attempt": run.get("run_attempt"),
                         "url": f"https://github.com/{REPO}/actions/runs/{run['id']}",
                         "jobs": sorted(j["name"] for j in jobs["jobs"])})
    return receipts

def candidate(commit, rollback):
    commit, rollback = sha(commit), sha(rollback)
    require(git("rev-parse", "HEAD") == commit, "checkout is not candidate")
    require(not git("status", "--porcelain"), "candidate checkout must be clean")
    require(commit != rollback, "rollback must be a previous baseline")
    subprocess.run(["git", "merge-base", "--is-ancestor", rollback, commit], cwd=ROOT, check=True)
    pins = read_pins(commit)
    old = {s["name"]: s for s in read_pins(rollback)}
    version = tomllib.loads(git("show", commit + ":Cargo.toml"))["workspace"]["package"]["version"]
    require(re.fullmatch(r"\d+\.\d+\.\d+", version), "review version scheme")
    runs = ci_evidence(commit)
    rollback_runs = ci_evidence(rollback)
    changes = git("log", "--first-parent", "--format=%H %s", "-n", "100", f"{rollback}..{commit}").splitlines()
    return {"schema": 1, "candidate_version": f"{version}-dev.g{commit[:12]}", "commit": commit,
            "classification": "experimental-source-candidate", "native_ci": runs,
            "upstream_pins": pins,
            "upstream_changes": [{"engine": s["name"], "from": old[s["name"]]["commit"], "to": s["commit"]}
                                 for s in pins if s["commit"] != old[s["name"]]["commit"]],
            "change_log_first_parent_max_100": changes,
            "rollback": {"source_commit": rollback, "native_ci": rollback_runs, "binary_available": False},
            "independent_qa": "required-not-performed", "human_approval": "required-not-granted",
            "legal_review": "blocked-see-docs/legal-review.json",
            "public_release_allowed": False,
            "blockers": ["production native host and file admission", "all-engine link and export adapters",
                         "persistent recovery and platform validation", "license and brand clearance",
                         "native installer and independent QA"]}

def write_new(path, data):
    with Path(path).open("x", encoding="utf-8") as out:
        json.dump(data, out, indent=2, ensure_ascii=False)
        out.write("\n")

def main():
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="mode", required=True)
    scan = sub.add_parser("detect")
    scan.add_argument("--output", required=True)
    rc = sub.add_parser("candidate")
    rc.add_argument("--rollback", required=True)
    rc.add_argument("--output", required=True)
    args = p.parse_args()
    head = sha(git("rev-parse", "HEAD"))
    if args.mode == "detect":
        rows = upstream_inventory(read_pins(head))
        write_new(args.output, {"schema": 1, "mosaic_commit": head, "sources": rows})
        if any(r["state"] == "unknown" for r in rows):
            raise SystemExit("Incomplete upstream detection; no update approval")
        print("MOSAIC_M10_UPSTREAM_DETECTION_PASS")
    else:
        write_new(args.output, candidate(head, args.rollback))
        print("MOSAIC_M10_EXACT_CANDIDATE_EVIDENCE_PASS (not release approval)")
if __name__ == "__main__":
    main()
