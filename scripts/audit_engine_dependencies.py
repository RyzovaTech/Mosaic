"""Read-only lockfile inventory and Cargo license metadata evidence collection."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import tomllib

ROOT = Path(__file__).resolve().parents[1]
ENGINES = ("photocraft", "vectorcraft", "filmcraft", "effectcraft", "lightcraft", "designcraft", "pdfcraft")

def lock(name):
    return tomllib.loads((ROOT / "apps" / name / "Cargo.lock").read_text())["package"]

def source(p):
    return p.get("source") or ""

def key(p):
    return (p["name"], p["version"], source(p))

def is_git(p):
    return source(p).startswith("git+")

def is_registry(p):
    return source(p).startswith("registry+")

def repo_commit(s):
    repo = s.split("?", 1)[0].split("#", 1)[0].removesuffix(".git")
    return repo, s.rsplit("#", 1)[-1]

def inventory():
    engines, all_packages = [], []
    for name in ENGINES:
        packages = lock(name)
        all_packages.extend(packages)
        g = Counter(source(p) for p in packages if is_git(p))
        registry = sum(is_registry(p) for p in packages)
        local = sum(not source(p) for p in packages)
        if registry + local + sum(g.values()) != len(packages):
            raise SystemExit(f"unclassified dependency source: {name}")
        for s in g:
            if not re.fullmatch(r"[0-9a-f]{40}", repo_commit(s)[1]):
                raise SystemExit(f"unresolved Git source: {s}")
        engines.append(dict(name=name, packages=len(packages), registry=registry, local=local,
                            git=sum(g.values()), missingRegistryChecksum=sum(
                                is_registry(p) and not re.fullmatch(r"[0-9a-f]{64}", p.get("checksum", ""))
                                for p in packages),
                            gitSources=[dict(source=s, packages=n) for s, n in sorted(g.items())]))
    git = [p for p in all_packages if is_git(p)]
    registry = [p for p in all_packages if is_registry(p)]
    source_ids = {source(p) for p in git}
    commits = {repo_commit(s) for s in source_ids}
    aggregate = dict(packageEntries=len(all_packages), registryEntries=len(registry),
                     gitEntries=len(git), localEntries=sum(not source(p) for p in all_packages),
                     distinctGitSourceIds=len(source_ids), distinctGitRepoCommits=len(commits),
                     distinctGitRepositories=len({r for r, _ in commits}),
                     distinctRegistryPackageVersions=len({key(p) for p in registry}))
    return dict(schema=1, engines=engines, aggregate=aggregate), commits

def verify():
    actual, commits = inventory()
    expected = json.loads((ROOT / "docs/dependency-lock-inventory.json").read_text())
    if actual != expected:
        raise SystemExit("Lock inventory changed; review and update the recorded snapshot explicitly.")
    evidence = json.loads((ROOT / "docs/git-license-evidence.json").read_text())["sources"]
    recorded = {(e["repository"], e["commit"]) for e in evidence}
    if recorded != commits or len(recorded) != len(evidence):
        raise SystemExit("Git root manifest evidence coverage differs from lockfile commit inventory")
    if any(e["missingRegistryChecksum"] for e in actual["engines"]):
        raise SystemExit("Registry package checksum absent or malformed")
    print(json.dumps(actual["aggregate"], indent=2))
    print("Static lock inventory verified; licensing and distribution approval remain separate.")

def license_report(engine, metadata, output):
    m = json.loads(metadata.read_text())
    expected_root = (ROOT / "apps" / engine).resolve()
    if Path(m["workspace_root"]).resolve() != expected_root:
        raise SystemExit("Cargo metadata resolved the wrong workspace")
    packages = []
    for p in m["packages"]:
        license_file = p.get("license_file")
        path = Path(license_file) if license_file else None
        if path and not path.is_absolute():
            path = Path(p["manifest_path"]).parent / path
        present = path.is_file() if path else None
        packages.append(dict(name=p["name"], version=p["version"], source=p.get("source"),
                             license=p.get("license"), licenseFile=Path(license_file).name if license_file else None,
                             declaredLicenseFilePresent=present,
                             reviewNeeded=(not p.get("license") or (path is not None and not present))))
    packages.sort(key=key)
    seen = {key(p) for p in packages}
    unmatched = [dict(name=p["name"], version=p["version"], source=p.get("source"))
                 for p in lock(engine) if key(p) not in seen]
    report = dict(schema=1, engine=engine, scope="Cargo metadata default workspace resolution; not legal clearance",
                  resolvedPackages=len(packages), reviewNeeded=sum(p["reviewNeeded"] for p in packages),
                  licenseExpressions=dict(sorted(Counter(p["license"] or "UNDECLARED" for p in packages).items())),
                  unmatchedLockEntries=unmatched, packages=packages)
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(report, indent=2) + "\n")
    print(f"{engine}: {len(packages)} resolved package manifests, {report['reviewNeeded']} flagged, {len(unmatched)} unmatched lock entries")
    print("Review flags and unmatched entries are not suppressed or interpreted as license approval.")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--engine", choices=ENGINES)
    parser.add_argument("--metadata", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    verify()
    if args.engine:
        if not args.metadata or not args.output:
            parser.error("--engine needs --metadata and --output")
        license_report(args.engine, args.metadata, args.output)
    elif args.metadata or args.output:
        parser.error("--metadata and --output need --engine")

if __name__ == "__main__":
    main()
