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
def admit_restart_photo(source,session,commit,checkpoint):
    # Explicitly selected trusted synthetic session, not arbitrary manifest
    # paths or discovery. The operator must have stopped its process group.
    require(source.is_absolute() and source.resolve(strict=True)==source
            and session.resolve(strict=True)==session and source!=session
            and source.parent==session.parent,"separate canonical sibling sessions required")
    private_dir(source);private_dir(session)
    regular(source/"qa-preview",256)
    require((source/"qa-preview").read_text()=="internal synthetic preview only\n"+commit+"\n","same-revision preview source required")
    require(not os.path.lexists(source/"exit"),"clean or ambiguous source exit not admitted")
    identity=re.fullmatch(r"qa-photo-(checkpoint|draft)-([1-9][0-9]{0,19})-([1-9][0-9]{0,19})",checkpoint)
    require(identity is not None,"invalid checkpoint identifier")
    draft=identity[1]=="draft"
    folder=source/checkpoint
    private_dir(folder)
    receipt=folder/("draft.ready" if draft else "checkpoint.ready")
    regular(receipt,256)
    record=receipt.read_text()
    kind="MOSAIC_PHOTO_DRAFT" if draft else "MOSAIC_PHOTO_CHECKPOINT"
    match=re.fullmatch(kind+r" 1 ([A-Za-z0-9_-]{1,73}\.pcraft) ([1-9][0-9]{0,8})\n",record)
    require(match is not None,"invalid checkpoint receipt")
    name,size=match[1],int(match[2])
    if draft:require(name==f"draft-{identity[3]}.pcraft","draft receipt sequence mismatch")
    payload=folder/name
    before=regular(payload,128*1024*1024)
    require(before.st_size==size,"checkpoint length mismatch")
    destdir=session/("qa-photo-draft-restart" if draft else "qa-photo-restart");destdir.mkdir(mode=0o700)
    dest=destdir/"recovery.pcraft"
    # No overwrite, no source mutation; validate exact copy in a trusted
    # directory. This is not protection against hostile same-user changes.
    with payload.open("rb") as reader,dest.open("xb") as writer:
        data=reader.read(128*1024*1024+1)
        require(len(data)==size,"checkpoint changed while reading")
        writer.write(data);writer.flush();os.fsync(writer.fileno())
    dest.chmod(0o600)
    require(digest(dest)==digest(payload) and regular(payload,128*1024*1024).st_size==size,"checkpoint changed during transfer")
    for directory in (destdir,session):
        fd=os.open(directory,os.O_RDONLY|os.O_DIRECTORY)
        try:os.fsync(fd)
        finally:os.close(fd)
    print("MOSAIC_M13D_RESTART_DRAFT_ADMITTED" if draft else "MOSAIC_M13D_RESTART_CHECKPOINT_ADMITTED",flush=True)
    return "photo-draft" if draft else "1"
DRAFT_EXTENSIONS={"film":"fcproj","vectorcraft":"vectorcraft","effectcraft":"ecproj","designcraft":"designcraft","pdfcraft":"pdf","lightcraft":"snap"}
def admit_restart_native(source,session,commit,checkpoint):
    require(source.is_absolute() and source.resolve(strict=True)==source and session.resolve(strict=True)==session
            and source!=session and source.parent==session.parent,"separate canonical sibling sessions required")
    private_dir(source);private_dir(session)
    regular(source/"qa-preview",256)
    require((source/"qa-preview").read_text()=="internal synthetic preview only\n"+commit+"\n","same-revision preview source required")
    require(not os.path.lexists(source/"exit"),"clean or ambiguous source exit not admitted")
    identity=re.fullmatch(r"qa-(film|vectorcraft|effectcraft|designcraft|pdfcraft|lightcraft)-draft-([1-9][0-9]{0,19})-([1-9][0-9]{0,19})",checkpoint)
    require(identity is not None,"invalid native draft identifier")
    kind=identity[1];folder=source/checkpoint;private_dir(folder)
    receipt=folder/"draft.ready";regular(receipt,256)
    name="catalog.snap" if kind=="lightcraft" else f"draft-{identity[3]}.{DRAFT_EXTENSIONS[kind]}"
    pattern=r"MOSAIC_NATIVE_DRAFT 1 "+kind+" "+re.escape(name)+r" ([1-9][0-9]{0,8})"
    if kind=="lightcraft":pattern+=r" ([1-9][0-9]{0,8})"
    record=re.fullmatch(pattern+r"\n",receipt.read_text())
    require(record is not None,"invalid native draft receipt")
    sizes=[int(x) for x in record.groups()]
    require(sum(sizes)<=128*1024*1024,"draft total exceeds bound")
    pairs=[(name,"catalog.snap" if kind=="lightcraft" else "recovery."+DRAFT_EXTENSIONS[kind],sizes[0])]
    if kind=="lightcraft":pairs.append(("catalog.log","catalog.log",sizes[1]))
    for leaf,_,size in pairs:require(regular(folder/leaf,128*1024*1024).st_size==size,"draft length mismatch")
    destdir=session/f"qa-{kind}-draft-restart";destdir.mkdir(mode=0o700)
    for leaf,target,size in pairs:
        src=folder/leaf;dest=destdir/target
        with src.open("rb") as reader,dest.open("xb") as writer:
            data=reader.read(size+1);require(len(data)==size,"draft changed during read")
            writer.write(data);writer.flush();os.fsync(writer.fileno())
        dest.chmod(0o600)
        require(digest(dest)==digest(src) and regular(src,128*1024*1024).st_size==size,"draft changed during transfer")
    for directory in (destdir,session):
        fd=os.open(directory,os.O_RDONLY|os.O_DIRECTORY)
        try:os.fsync(fd)
        finally:os.close(fd)
    print("MOSAIC_M13D_NATIVE_RESTART_DRAFT_ADMITTED "+kind,flush=True)
    return kind+"-draft"
def launch(package,session,commit,recover_from=None,recover_checkpoint=None,managed_x11=False):
    check(package,commit)
    require(sys.platform=="linux" and platform.machine()=="x86_64","Linux x86-64 only")
    require(os.environ.get("DISPLAY") and os.environ.get("MOSAIC_PRIVATE_XVFB")=="1","authorized isolated X11 display required (run xvfb-run or approved private GUI session)")
    private_dir(session)
    require(not any(os.path.lexists(session/n) for n in ("root","request","reply","exit","qa-preview","launch-profile","qa-photo-restart","qa-photo-draft-restart",*(f"qa-{kind}-draft-restart" for kind in DRAFT_EXTENSIONS),*TARGETS[1:])),"fresh synthetic session required")
    require((recover_from is None)==(recover_checkpoint is None),"both explicit recovery arguments required")
    # Trusted locally staged binaries only; ldd is not a sandbox or signature check.
    for t in TARGETS:
        result=subprocess.run(["ldd",str(package/"bin"/t)],capture_output=True,text=True,check=True,timeout=30)
        require("not found" not in result.stdout,"missing runtime dependency: "+t)
    profile=session/"launch-profile";profile.mkdir(mode=0o700)
    env=dict(os.environ,HOME=str(profile),MOSAIC_BATCH_DIR=str(session),MOSAIC_PEER_BIN_DIR=str(package/"bin"),WGPU_BACKEND="vulkan")
    for key in ("WAYLAND_DISPLAY","MOSAIC_FIXTURE_AUTO_RESTORE","MOSAIC_QA_RESTART_RECOVERY","MOSAIC_MANAGED_X11"):env.pop(key,None)
    if managed_x11:env["MOSAIC_MANAGED_X11"]="1"
    if recover_from is not None:
        admit=admit_restart_photo if recover_checkpoint.startswith("qa-photo-") else admit_restart_native
        env["MOSAIC_QA_RESTART_RECOVERY"]=admit(recover_from,session,commit,recover_checkpoint)
    for key,name in (("XDG_CONFIG_HOME","config"),("XDG_DATA_HOME","data"),("XDG_CACHE_HOME","cache"),("XDG_STATE_HOME","state"),("TMPDIR","tmp")):
        path=profile/name;path.mkdir(mode=0o700);env[key]=str(path)
    with (session/"qa-preview").open("x") as f:
        f.write("internal synthetic preview only\n"+commit+"\n");f.flush();os.fsync(f.fileno())
    fd=os.open(session,os.O_RDONLY|os.O_DIRECTORY)
    try:os.fsync(fd)
    finally:os.close(fd)
    print("MOSAIC_M13_LOCAL_LAUNCH_ADMITTED",flush=True)
    executable=str(package/"bin/host")
    # The installed application starts through its native default entry point.
    os.execve(executable,[executable],env)
def main():
    p=argparse.ArgumentParser(description=__doc__)
    sub=p.add_subparsers(dest="mode",required=True)
    for mode in ("stage","check","launch"):
        q=sub.add_parser(mode);q.add_argument("--package",type=Path,required=True);q.add_argument("--commit",required=True)
        q.add_argument("--acknowledge-internal",action="store_true",required=True,help="operator confirms authorized internal synthetic QA, not public distribution")
        if mode=="stage":q.add_argument("--bins",type=Path,required=True)
        if mode=="launch":
            q.add_argument("--session",type=Path,required=True)
            q.add_argument("--managed-x11",action="store_true",help="explicit isolated EWMH window-manager preview")
            q.add_argument("--recover-from",type=Path,help="explicit stopped private synthetic source session")
            q.add_argument("--recover-checkpoint",help="explicit acknowledged checkpoint directory name")
    a=p.parse_args()
    package=a.package.absolute()
    if a.mode=="stage":stage(a.bins.absolute(),package,a.commit)
    elif a.mode=="check":check(package,a.commit);print("MOSAIC_M13_LOCAL_INTEGRITY_PASS")
    else:launch(package,a.session.absolute(),a.commit,a.recover_from.absolute() if a.recover_from else None,a.recover_checkpoint,a.managed_x11)
if __name__=="__main__":main()
