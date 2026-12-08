#!/usr/bin/env python3
"""Exact input identity and same-run artifact verification, no prefix reuse."""
import argparse
import hashlib
import json
import os
import pathlib
import re
import subprocess

ROOT = pathlib.Path(__file__).resolve().parents[1]
TARGETS = ("host", "photocraft", "filmcraft", "vectorcraft", "effectcraft", "lightcraft", "designcraft", "pdfcraft")
COMMON = ("scripts/build-native-peer.sh", "scripts/native-ci-deps.sh", "scripts/native-ci-artifacts.py", ".github/workflows/unified-native-batch.yml")
STAGED = ("workspace.rs", "document_service.rs", "file_admission.rs", "native_document_flow.rs", "save_publication.rs")

def run(*args):
    return subprocess.check_output(args, cwd=ROOT)

def digest(data):
    return hashlib.sha256(data).hexdigest()

def file_digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def source_key(target):
    if target not in TARGETS:
        raise ValueError("unknown target")
    paths = list(COMMON)
    if target == "host":
        paths += ["Cargo.toml", "Cargo.lock", "apps/mosaic", "crates/mosaic-core", ".cargo"]
    else:
        paths += [f"apps/{target}", "integration/native-composition/batch-peer.rs",
                  f"integration/native-composition/batch-{target}.rs"]
        paths += [f"crates/mosaic-core/src/{name}" for name in STAGED]
    # Tree object hashes include nested file content, permissions, lockfiles,
    # config, vendored assets and pinned localization revision.
    subprocess.run(["git", "diff", "--quiet", "HEAD", "--", *paths], cwd=ROOT, check=True)
    return digest(run("git", "ls-tree", "HEAD", "--", *sorted(paths)))

def environment_key():
    # Reuse only on matching compiler, runner image, native package versions,
    # architecture and system toolchain. No approximate prefix cache restore.
    parts = [
        run("rustc", "+1.100.0", "-vV"), run("cargo", "+1.100.0", "-V"),
        run("cc", "--version"), run("ld", "--version"),
        run("uname", "-m"), pathlib.Path("/etc/os-release").read_bytes(),
        run("dpkg-query", "-W", "-f=${Package}=${Version}\n"),
    ]
    for name in ("ImageOS", "ImageVersion", "RUNNER_ARCH", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CC", "CXX", "CFLAGS", "CXXFLAGS", "LDFLAGS"):
        parts.append((name + "=" + os.environ.get(name, "")).encode())
    return digest(b"\0".join(parts))

def check_payload(directory, target, env=None):
    meta = json.loads((directory / "build.json").read_text())
    binary = directory / "binary"
    if (meta["target"] != target or meta["source"] != source_key(target)
            or (env is not None and meta["environment"] != env)
            or not re.fullmatch(r"[0-9a-f]{64}", meta["environment"])
            or not binary.is_file() or binary.is_symlink()
            or binary.stat().st_size == 0 or file_digest(binary) != meta["sha256"]):
        raise ValueError("native artifact input/digest mismatch: " + target)
    return meta

def main():
    p = argparse.ArgumentParser()
    p.add_argument("mode", choices=["key", "seal", "verify-cache", "stage", "collect"])
    p.add_argument("target", choices=TARGETS + ("all",))
    p.add_argument("directory", nargs="?", type=pathlib.Path)
    p.add_argument("--output", type=pathlib.Path)
    a = p.parse_args()
    if a.mode == "key":
        print(f"mosaic-native-v1-{a.target}-{source_key(a.target)}-{environment_key()}")
    elif a.mode == "seal":
        binary = a.directory / "binary"
        if not binary.is_file() or binary.is_symlink() or not binary.stat().st_size:
            raise ValueError("missing binary")
        (a.directory / "build.json").write_text(json.dumps({
            "target": a.target, "source": source_key(a.target),
            "environment": environment_key(), "sha256": file_digest(binary),
        }, sort_keys=True) + "\n")
    elif a.mode == "verify-cache":
        check_payload(a.directory, a.target, environment_key())
        print("MOSAIC_NATIVE_EXACT_CACHE_PASS", a.target)
    elif a.mode == "stage":
        import shutil
        check_payload(a.directory, a.target, environment_key())
        a.output.mkdir()
        for name in ("binary", "build.json"):
            shutil.copyfile(a.directory / name, a.output / name)
        (a.output / "run.json").write_text(json.dumps({
            "commit": run("git", "rev-parse", "HEAD").decode().strip(),
            "run": os.environ["GITHUB_RUN_ID"],
        }) + "\n")
    else:
        import shutil
        if a.target != "all":
            raise ValueError("collect requires all eight targets")
        if {d.name for d in a.directory.iterdir()} != {"native-" + t for t in TARGETS}:
            raise ValueError("missing or unexpected same-run artifacts")
        a.output.mkdir()
        for target in TARGETS:
            src = a.directory / ("native-" + target)
            if {d.name for d in src.iterdir()} != {"binary", "build.json", "run.json"}:
                raise ValueError("unexpected artifact contents")
            check_payload(src, target)
            receipt = json.loads((src / "run.json").read_text())
            if receipt != {"commit": run("git", "rev-parse", "HEAD").decode().strip(), "run": os.environ["GITHUB_RUN_ID"]}:
                raise ValueError("artifact from wrong commit or run")
            dst = a.output / target
            shutil.copyfile(src / "binary", dst)
            dst.chmod(0o700)
            # Runtime runner can differ from builder image patch level. Verify
            # dynamic loader dependencies before executing any native fixture.
            linked = run("ldd", str(dst)).decode()
            if "not found" in linked:
                raise ValueError("missing runtime dependency: " + target)
            print("MOSAIC_NATIVE_ARTIFACT_VERIFIED", target)

if __name__ == "__main__":
    main()
