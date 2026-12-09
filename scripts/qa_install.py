#!/usr/bin/env python3
"""Local internal native-preview staging, integrity check and launch.
Not a production installer, distribution permission, or binary attestation.
No network, archive extraction, public artifact upload or automatic deletion.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import stat
import subprocess
import sys

TARGETS=("host","photocraft","vectorcraft","filmcraft","effectcraft","lightcraft","designcraft","pdfcraft")
ROOT=Path(__file__).resolve().parents[1]
MAX_BINARY=1024*1024*1024
def require(ok,message):
    if not ok:raise ValueError(message)
def exact_sha(value):
    require(re.fullmatch(r"[0-9a-f]{40}",value) is not None,"exact source SHA required")
    return value
def regular(path,limit=MAX_BINARY):
    m=path.lstat()
    require(stat.S_ISREG(m.st_mode) and m.st_nlink==1 and 0<m.st_size<=limit,"unsafe/missing/oversize file: "+str(path))
    return m
def private_dir(path):
    m=path.lstat()
    require(stat.S_ISDIR(m.st_mode) and m.st_uid==os.getuid() and m.st_mode&0o077==0,"private owned directory required: "+str(path))
def digest(path):
    regular(path)
    with path.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def elf(path):
    regular(path)
    with path.open("rb") as f:header=f.read(20)
    require(len(header)==20 and header[:6]==b"\x7fELF\x02\x01" and header[18:20]==b"\x3e\x00","expected x86-64 Linux ELF: "+path.name)
def allowed():
    return {"launch.py","LICENSE","NOTICE",*("bin/"+t for t in TARGETS),
            *("notices/"+t+"/"+n for t in TARGETS[1:] for n in ("LICENSE-MIT","LICENSE-APACHE","NOTICE","LICENSE-brand.txt","LICENSE-app-icon.txt"))}
def stage(bins,package,commit,root=ROOT):
    exact_sha(commit)
    require(subprocess.check_output(["git","rev-parse","HEAD"],cwd=root,text=True).strip()==commit,"source checkout mismatch")
    subprocess.run(["git","diff","--quiet","HEAD","--"],cwd=root,check=True)
    require(set(p.name for p in bins.iterdir())==set(TARGETS),"exact eight local binaries required")
    for t in TARGETS:elf(bins/t)
    # Caller supplies trusted locally built or already verified same-run inputs.
    # Hashing at staging does not establish source provenance of arbitrary bytes.
    package.mkdir(mode=0o700)
    (package/"bin").mkdir(mode=0o700)
    (package/"notices").mkdir(mode=0o700)
    mapping={"launch.py":root/"scripts/qa_install.py","LICENSE":root/"LICENSE","NOTICE":root/"NOTICE"}
    for t in TARGETS:
        mapping["bin/"+t]=bins/t
        if t=="host":continue
        (package/"notices"/t).mkdir(mode=0o700)
        source=root/"apps"/t
        for name in ("LICENSE-MIT","LICENSE-APACHE","NOTICE"):mapping["notices/"+t+"/"+name]=source/name
        mapping["notices/"+t+"/LICENSE-brand.txt"]=source/"docs/brand/LICENSE-brand.txt"
        mapping["notices/"+t+"/LICENSE-app-icon.txt"]=source/"assets/app-icon/LICENSE.txt"
    require(set(mapping)==allowed(),"unexpected install contents")
    checks={}
    for rel,src in sorted(mapping.items()):
        regular(src)
        dst=package/rel
        with src.open("rb") as reader,dst.open("xb") as writer:shutil.copyfileobj(reader,writer)
        dst.chmod(0o700 if rel.startswith("bin/") else 0o600)
        checks[rel]=digest(dst)
        require(checks[rel]==digest(src),"input changed while staging")
    manifest={"schema":1,"commit":commit,"classification":"internal-synthetic-qa-only","architecture":"linux-x86_64","sha256":checks}
    with (package/"manifest.json").open("x") as f:json.dump(manifest,f,indent=2,sort_keys=True)
    (package/"manifest.json").chmod(0o600)
    check(package,commit)
    print("MOSAIC_M13_LOCAL_STAGE_PASS",flush=True)
def check(package,commit):
    exact_sha(commit);private_dir(package)
    regular(package/"manifest.json",1024*1024)
    m=json.loads((package/"manifest.json").read_text())
    require(m.get("schema")==1 and m.get("commit")==commit and m.get("classification")=="internal-synthetic-qa-only" and m.get("architecture")=="linux-x86_64","package identity mismatch")
    require(set(m["sha256"])==allowed(),"unexpected manifest file set")
    actual=set()
    for directory,dirs,names in os.walk(package,followlinks=False):
        for name in dirs:private_dir(Path(directory)/name)
        for name in names:
            item=Path(directory)/name
            regular(item);actual.add(item.relative_to(package).as_posix())
    require(actual==allowed()|{"manifest.json"},"unexpected/missing package files")
    for rel,expected in m["sha256"].items():
        require(re.fullmatch(r"[0-9a-f]{64}",expected) and digest(package/rel)==expected,"package digest mismatch: "+rel)
    for t in TARGETS:
        elf(package/"bin"/t)
        require(os.access(package/"bin"/t,os.X_OK),"binary not executable")
    return m
def launch(package,session,commit):
    check(package,commit)
    require(sys.platform=="linux" and platform.machine()=="x86_64","Linux x86-64 only")
    require(os.environ.get("DISPLAY") and os.environ.get("MOSAIC_PRIVATE_XVFB")=="1","authorized isolated X11 display required (run xvfb-run or approved private GUI session)")
    private_dir(session)
    require(not any((session/n).exists() for n in ("root","request","reply","exit","qa-preview","launch-profile",*TARGETS[1:])),"fresh synthetic session required")
    # Trusted locally staged binaries only; ldd is not a sandbox or signature check.
    for t in TARGETS:
        result=subprocess.run(["ldd",str(package/"bin"/t)],capture_output=True,text=True,check=True,timeout=30)
        require("not found" not in result.stdout,"missing runtime dependency: "+t)
    profile=session/"launch-profile";profile.mkdir(mode=0o700)
    env=dict(os.environ,HOME=str(profile),MOSAIC_BATCH_DIR=str(session),MOSAIC_PEER_BIN_DIR=str(package/"bin"),WGPU_BACKEND="vulkan")
    for key in ("WAYLAND_DISPLAY","MOSAIC_FIXTURE_AUTO_RESTORE"):env.pop(key,None)
    for key,name in (("XDG_CONFIG_HOME","config"),("XDG_DATA_HOME","data"),("XDG_CACHE_HOME","cache"),("XDG_STATE_HOME","state"),("TMPDIR","tmp")):
        path=profile/name;path.mkdir(mode=0o700);env[key]=str(path)
    with (session/"qa-preview").open("x") as f:f.write("internal synthetic preview only\n")
    print("MOSAIC_M13_LOCAL_LAUNCH_ADMITTED",flush=True)
    executable=str(package/"bin/host")
    os.execve(executable,[executable,"--private-native-composition"],env)
def main():
    p=argparse.ArgumentParser(description=__doc__)
    sub=p.add_subparsers(dest="mode",required=True)
    for mode in ("stage","check","launch"):
        q=sub.add_parser(mode);q.add_argument("--package",type=Path,required=True);q.add_argument("--commit",required=True)
        q.add_argument("--acknowledge-internal",action="store_true",required=True,help="operator confirms authorized internal synthetic QA, not public distribution")
        if mode=="stage":q.add_argument("--bins",type=Path,required=True)
        if mode=="launch":q.add_argument("--session",type=Path,required=True)
    a=p.parse_args()
    package=a.package.absolute()
    if a.mode=="stage":stage(a.bins.absolute(),package,a.commit)
    elif a.mode=="check":check(package,a.commit);print("MOSAIC_M13_LOCAL_INTEGRITY_PASS")
    else:launch(package,a.session.absolute(),a.commit)
if __name__=="__main__":main()
