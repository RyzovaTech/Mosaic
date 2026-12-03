#!/usr/bin/env python3
"""Exercise the real Rust Mosaic shell on an isolated Xvfb display."""
import argparse,os,pathlib,subprocess,time
from Xlib import X,XK,display
from Xlib.ext import xtest

def require(ok,message):
    if not ok: raise RuntimeError(message)

def publish(path,value):
    tmp=path.with_suffix(".tmp");tmp.write_text(value);tmp.replace(path)

def main():
    require(os.environ.get("MOSAIC_PRIVATE_XVFB")=="1","private display required")
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shell",type=pathlib.Path)
    parser.add_argument("bins",type=pathlib.Path)
    parser.add_argument("base",type=pathlib.Path)
    parser.add_argument("--chooser-only",action="store_true")
    args=parser.parse_args()
    shell,bins,base=(path.resolve(strict=True) for path in (args.shell,args.bins,args.base))
    profile=base/"host-profile";profile.mkdir()
    env=dict(os.environ,MOSAIC_BATCH_DIR=str(base),MOSAIC_PEER_BIN_DIR=str(bins),HOME=str(profile))
    env.pop("WAYLAND_DISPLAY",None)
    for key,name in (("XDG_CONFIG_HOME","config"),("XDG_DATA_HOME","data"),("XDG_CACHE_HOME","cache"),("XDG_STATE_HOME","state"),("TMPDIR","tmp")):
        path=profile/name;path.mkdir();env[key]=str(path)
    log=(base/"host.log").open("w")
    proc=subprocess.Popen([str(shell),"--private-native-composition"],env=env,stdin=subprocess.DEVNULL,stdout=log,stderr=subprocess.STDOUT)
    d=display.Display();root=d.screen().root;seq=0
    def wait(fn,label,seconds=30,allow_exit=False):
        deadline=time.monotonic()+seconds
        while time.monotonic()<deadline:
            require(allow_exit or proc.poll() is None,f"host exited early: {proc.returncode}")
            result=fn()
            if result:return result
            time.sleep(.06)
        raise RuntimeError(f"timeout: {label}")
    def read(name):
        p=base/name
        return p.read_text() if p.is_file() else ""
    def status():
        rows=read("status").splitlines()
        if not rows:return "",{}
        return rows[0].split()[1],{v[1]:(int(v[2]),int(v[3]),int(v[4])) for row in rows[1:] if len(v:=row.split())==5}
    def ask(op,allow_exit=False):
        nonlocal seq
        seq+=1;publish(base/"request",f"{seq} {op}\n")
        def reply():
            fields=read("reply").split()
            return fields[1:] if fields and int(fields[0])==seq else None
        return wait(reply,op,seconds=90,allow_exit=allow_exit)
    def layout_position(name):
        for line in read("layout").splitlines():
            key,x,y=line.split()
            if key==name:return int(x),int(y)
    def click(name):
        x,y=wait(lambda:layout_position(name),name)
        g=host.get_geometry()
        xtest.fake_input(d,X.MotionNotify,x=g.x+x,y=g.y+y)
        xtest.fake_input(d,X.ButtonPress,1);xtest.fake_input(d,X.ButtonRelease,1);d.sync()
    def topology(active):
        name,peers=status()
        require(name==active,f"unexpected active {name}")
        top=[w.id for w in root.query_tree().children if w.get_attributes().map_state==X.IsViewable]
        require(top==[host.id],f"unexpected top-level windows {top}")
        for n,(xid,slot,ready) in peers.items():
            require(ready and xid,"peer not ready")
            child=d.create_resource_object("window",xid);parent=d.create_resource_object("window",slot)
            require(parent.query_tree().parent.id==host.id and child.query_tree().parent.id==slot,"invalid native topology")
            require((child.get_attributes().map_state==X.IsViewable)==(active==n),f"visibility mismatch {n}")
        if active!="home":
            focus=d.get_input_focus().focus
            require(focus.id==peers[active][0],"native focus not transferred")
        return peers
    def select(name):
        click("home" if name=="home" else "tab_"+name)
        wait(lambda:status()[0]==name,"selected "+name)
        time.sleep(.2);topology(name)
    def open_chooser(name):
        wait(lambda:host.get_attributes().map_state==X.IsViewable,"viewable Rust host")
        click("plus")
        wait(lambda:layout_position("open_"+name),"chooser layout after + Workspace click")
    def open_editor(name):
        open_chooser(name)
        click("open_"+name)
        wait(lambda:status()[0]==name and status()[1].get(name,(0,0,0))[2]==1,"open "+name,seconds=110)
        time.sleep(.3);topology(name)
    def pointer_and_keys(name):
        state=ask("state");require(state[0]=="state","missing state")
        before_pointer,before_keys=int(state[2]),int(state[3])
        xid,slot,_=status()[1][name];g=host.get_geometry();s=d.create_resource_object("window",slot).get_geometry()
        xtest.fake_input(d,X.MotionNotify,x=g.x+s.x+min(400,s.width//2),y=g.y+s.y+min(300,s.height//2))
        d.sync()
        wait(lambda:int(ask("state")[2])>before_pointer,name+" pointer",seconds=15)
        key=d.keysym_to_keycode(XK.string_to_keysym("Escape"))
        xtest.fake_input(d,X.KeyPress,key);xtest.fake_input(d,X.KeyRelease,key);d.sync()
        wait(lambda:int(ask("state")[3])>before_keys,name+" keyboard",seconds=15)
        print("MOSAIC_R12_NATIVE_INPUT_PASS",name,flush=True)
    def chord(*names):
        keys=[d.keysym_to_keycode(XK.string_to_keysym(n)) for n in names]
        for k in keys:xtest.fake_input(d,X.KeyPress,k)
        for k in reversed(keys):xtest.fake_input(d,X.KeyRelease,k)
        d.sync()
    def finish(name):
        require(ask("finish")[0]=="saved",name+" fixture save")
        wait(lambda:name not in status()[1],"acknowledged close "+name)
        require((base/name/"exit").read_text()=="clean\n","missing peer shutdown ack")
        print("MOSAIC_R12_WORKSPACE_PASS",name,flush=True)
    try:
        host=d.create_resource_object("window",int(wait(lambda:read("root"),"Rust root handle")))
        wait(lambda:bool(read("layout")),"Rust host layout")
        if args.chooser_only:
            wait(lambda:host.get_attributes().map_state==X.IsViewable,"viewable Rust host")
            topology("home")
            open_chooser("photocraft")
            expected=("photocraft","vectorcraft","filmcraft","effectcraft","lightcraft","designcraft","pdfcraft")
            require(all(layout_position("open_"+name) is not None for name in expected),
                    "chooser did not expose all seven workspace buttons")
            require(status()==("home",{}),"chooser preflight unexpectedly opened an editor")
            click("plus")
            wait(lambda:layout_position("open_photocraft") is None,"chooser close after + Workspace click")
            require(ask("quit",allow_exit=True)==["quit"],"host quit ack")
            require(proc.wait(timeout=30)==0 and read("exit")=="clean\n","clean root exit")
            print("MOSAIC_R12_NATIVE_CHOOSER_PREFLIGHT_PASS",flush=True)
            return
        open_editor("photocraft");pointer_and_keys("photocraft")
        require(ask("edit")[-2:]==["1","1"],"Photo dirty fixture")
        require(ask("close")[0]=="refused","Photo dirty close")
        # Exercise the original editor shortcut, not a synthetic engine undo call.
        chord("Control_L","z")
        wait(lambda:ask("probe")[0]=="undo","original Photo undo pixels",seconds=20)
        chord("Control_L","Shift_L","z")
        wait(lambda:ask("probe")[0]=="redo","original Photo redo pixels",seconds=20)
        print("MOSAIC_R12_PHOTO_NATIVE_UNDO_REDO_PASS",flush=True)
        for name in ("filmcraft","vectorcraft","effectcraft","lightcraft","designcraft","pdfcraft"):
            open_editor(name);pointer_and_keys(name)
            if name=="filmcraft":
                require(ask("edit")[-2:]==["1","1"],"Film dirty fixture")
                require(ask("close")[0]=="refused","Film dirty close")
            select("home");select("photocraft")
            require(ask("state")[-2:]==["1","1"],"persistent Photo session")
            if name=="filmcraft":
                host.configure(width=1120,height=760);d.sync()
                def resized():
                    for n,(xid,slot,_) in status()[1].items():
                        g=d.create_resource_object("window",xid).get_geometry()
                        s=d.create_resource_object("window",slot).get_geometry()
                        if g.width!=s.width or g.height!=s.height or g.width>1120:return False
                    return True
                wait(resized,"native resize")
                topology("photocraft");print("MOSAIC_R12_RESIZE_PASS",flush=True)
            select(name)
            if name=="filmcraft":
                for turn in range(3):
                    for editor in ("photocraft","filmcraft"):
                        select(editor)
                        require(ask("state")[-2:]==["1","1"],f"{editor} dirty state after switch {turn+1}")
                        require(ask("probe")[0]=="redo",f"{editor} original content before undo")
                        # Trigger the originals' Edit commands through XTEST, never fixture IPC.
                        chord("Control_L","z")
                        wait(lambda:ask("probe")[0]=="undo",f"{editor} native Undo after switch",seconds=20)
                        chord("Control_L","Shift_L","z")
                        wait(lambda:ask("probe")[0]=="redo",f"{editor} native Redo after switch",seconds=20)
                        require(ask("state")[-2:]==["1","1"],f"{editor} original content restored")
                        topology(editor)
                print("MOSAIC_R12_PHOTO_FILM_SWITCH_COMMANDS_PASS",flush=True)
            finish(name)
            wait(lambda:status()[0]=="photocraft","return to Photo")
            time.sleep(.2);topology("photocraft")
        require(ask("state")[-2:]==["1","1"],"Photo state across six other editors")
        finish("photocraft")
        wait(lambda:status()[0]=="home" and not status()[1],"all native peers closed")
        require(ask("quit",allow_exit=True)==["quit"],"host quit ack")
        require(proc.wait(timeout=30)==0 and read("exit")=="clean\n","clean root exit")
        print("MOSAIC_R12_SEVEN_IN_ONE_RUST_SHELL_PASS",flush=True)
    except Exception:
        # Collect bounded evidence before termination destroys the X11 window.
        print(f"--- layout ---\n{read('layout')[-4096:]}--- status ---\n{read('status')[-4096:]}",flush=True)
        try:
            print(f"X11 focus={d.get_input_focus().focus!r}; "
                  f"root children={[w.id for w in root.query_tree().children]}",flush=True)
            if "host" in locals():
                g=host.get_geometry()
                print(f"host={host.id} map={host.get_attributes().map_state} "
                      f"geometry={g.x},{g.y} {g.width}x{g.height}",flush=True)
        except Exception as diagnostic_error:
            print(f"X11 snapshot unavailable: {diagnostic_error}",flush=True)
        raise
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:proc.wait(timeout=5)
            except subprocess.TimeoutExpired:proc.kill();proc.wait(timeout=5)
        log.close()
        for path in sorted(base.glob("*/peer.log"))+[base/"host.log"]:
            print(f"--- {path.name} ({path.parent.name}) ---",flush=True)
            print(path.read_text(errors="replace")[-18000:],flush=True)
        d.close()

if __name__=="__main__":main()
