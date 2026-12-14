#!/usr/bin/env python3
"""Exercise the real Rust Mosaic shell on an isolated Xvfb display."""
import argparse,hashlib,os,pathlib,signal,subprocess,time
from menu_locator import snapshot_words,snapshot_dialog_words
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
    parser.add_argument("--menu-preflight",action="store_true")
    parser.add_argument("--restart-only",action="store_true")
    parser.add_argument("--lifecycle-only",action="store_true")
    parser.add_argument("--auto-restore",action="store_true")
    parser.add_argument("--live-files-only",action="store_true")
    parser.add_argument("--m1-only",action="store_true")
    parser.add_argument("--link-only",action="store_true")
    parser.add_argument("--qa-package",type=pathlib.Path)
    parser.add_argument("--qa-commit")
    parser.add_argument("--managed-x11",action="store_true")
    parser.add_argument("--clipboard-text",action="store_true")
    parser.add_argument("--native-editor-clipboard",action="store_true")
    parser.add_argument("--remaining-recovery",choices=("vectorcraft","effectcraft","designcraft","pdfcraft","lightcraft"))
    parser.add_argument("--draft-recovery",action="store_true")
    parser.add_argument("--auto-draft",action="store_true")
    parser.add_argument("--photo-draft",action="store_true")
    parser.add_argument("--film-recovery",action="store_true")
    parser.add_argument("--host-crash-source",action="store_true")
    parser.add_argument("--host-crash-draft",action="store_true")
    parser.add_argument("--host-draft-engine",choices=("filmcraft","vectorcraft","effectcraft","designcraft","pdfcraft","lightcraft"))
    parser.add_argument("--host-crash-recover",type=pathlib.Path)
    args=parser.parse_args()
    require(not (args.clipboard_text or args.native_editor_clipboard) or args.managed_x11,"clipboard test requires managed installed preview")
    require(not (args.clipboard_text and args.native_editor_clipboard),"separate clipboard qualification modes")
    require(not args.managed_x11 or (args.qa_package and not (args.host_crash_source or args.host_crash_recover or args.photo_draft or args.film_recovery or args.remaining_recovery)),"managed X11 requires dedicated installed preview")
    require(not args.host_draft_engine or args.host_crash_draft,"native engine requires host draft mode")
    require(not args.host_crash_draft or args.host_crash_source or args.host_crash_recover,"host draft mode requires crash source or recovery")
    require(not args.auto_draft or args.photo_draft or args.draft_recovery,"automatic mode requires draft recovery")
    require(not args.draft_recovery or (args.film_recovery or args.remaining_recovery in ("designcraft","pdfcraft","vectorcraft","effectcraft","lightcraft")),"draft mode requires supported recovery mode")
    require(sum((args.host_crash_source,bool(args.host_crash_recover),args.film_recovery,bool(args.remaining_recovery),args.photo_draft))<=1,"conflicting recovery modes")
    require(not (args.host_crash_source or args.host_crash_recover or args.film_recovery or args.remaining_recovery or args.photo_draft) or args.qa_package is not None,"installed recovery mode required")
    require(sum((args.chooser_only,args.menu_preflight,args.restart_only,args.lifecycle_only,args.auto_restore,args.live_files_only,args.m1_only,args.link_only,args.qa_package is not None))<=1,"conflicting test modes")
    shell,bins,base=(path.resolve(strict=True) for path in (args.shell,args.bins,args.base))
    if args.m1_only:(base/"m1-fixture").write_text("private native document fixture\n")
    if args.link_only:(base/"link-fixture").write_text("private native artwork\n")
    if args.lifecycle_only:(base/"resource-fixture").write_text("private resource observations\n")
    profile=base/"host-profile";profile.mkdir()
    env=dict(os.environ,MOSAIC_BATCH_DIR=str(base),MOSAIC_PEER_BIN_DIR=str(bins),HOME=str(profile))
    env.pop("WAYLAND_DISPLAY",None)
    env.pop("MOSAIC_FIXTURE_AUTO_RESTORE",None)
    if args.auto_restore:env["MOSAIC_FIXTURE_AUTO_RESTORE"]="1"
    for key,name in (("XDG_CONFIG_HOME","config"),("XDG_DATA_HOME","data"),("XDG_CACHE_HOME","cache"),("XDG_STATE_HOME","state"),("TMPDIR","tmp")):
        path=profile/name;path.mkdir();env[key]=str(path)
    log=(base/"host.log").open("w")
    command=[str(shell),"--private-native-composition"]
    if args.qa_package:
        require(bool(args.qa_commit),"exact internal QA commit required")
        package=args.qa_package.resolve(strict=True)
        command=["/usr/bin/python3",str(package/"launch.py"),"launch","--package",str(package),"--session",str(base),"--commit",args.qa_commit,"--acknowledge-internal"]
        if args.host_crash_recover:
            old=args.host_crash_recover.resolve(strict=True)
            if args.host_draft_engine:
                kind="film" if args.host_draft_engine=="filmcraft" else args.host_draft_engine
                candidates=list(old.glob("qa-"+kind+"-draft-*/draft.ready"))
                require(len(candidates)==1,"explicit native source receipt")
                receipt=candidates[0].read_text().split()
                require(len(receipt)==(6 if kind=="lightcraft" else 5) and receipt[:3]==["MOSAIC_NATIVE_DRAFT","1",kind],"typed native receipt")
                relative=pathlib.Path(candidates[0].parent.name)/receipt[3]
            elif args.host_crash_draft:
                candidates=list(old.glob("qa-photo-draft-*/draft.ready"))
                require(len(candidates)==1,"explicit single source draft receipt")
                receipt=candidates[0].read_text().split()
                require(len(receipt)==4 and receipt[:2]==["MOSAIC_PHOTO_DRAFT","1"],"draft receipt kind")
                relative=pathlib.Path(candidates[0].parent.name)/receipt[2]
            else:
                record=(old/"ui-checkpoint-status").read_text().split()
                require(len(record)==2 and record[0]=="saved","source checkpoint acknowledged")
                relative=pathlib.Path(record[1])
            require(len(relative.parts)==2,"source checkpoint identity")
            checkpoint=old/relative
            checkpoint_bytes=checkpoint.read_bytes()
            command+=["--recover-from",str(old),"--recover-checkpoint",relative.parts[0]]
    if args.managed_x11:
        command+=["--managed-x11"]
        probe_display=display.Display()
        deadline=time.monotonic()+15
        wm_atom=probe_display.intern_atom("_NET_SUPPORTING_WM_CHECK")
        while time.monotonic()<deadline:
            prop=probe_display.screen().root.get_full_property(wm_atom,X.AnyPropertyType)
            if prop and len(prop.value)==1 and prop.value[0]:break
            time.sleep(.1)
        else:raise RuntimeError("managed X11 window manager not ready")
        probe_display.close()
    proc=subprocess.Popen(command,env=env,stdin=subprocess.DEVNULL,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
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
    def chrome_frame():
        fields=read("chrome-input-frame").split()
        return tuple(map(int,fields)) if len(fields)==5 else None
    def click(name,button=1,terminal=False):
        require(not terminal or (name=="ui_exit_preview" and button==1),"terminal click is reserved for Exit preview")
        # Observe a stable layout on successive actual host frames. XSync
        # only synchronizes with the server, not egui's event processing.
        require(button in (1,3),"unsupported chrome test mouse button")
        pos=wait(lambda:layout_position(name),name)
        initial=wait(chrome_frame,"first chrome input frame")
        def stable():
            frame=chrome_frame()
            return frame if frame and frame[0]>initial[0] and layout_position(name)==pos else None
        settled=wait(stable,"stable chrome layout "+name,seconds=10)
        x,y=pos;g=root.translate_coords(host,0,0) if args.managed_x11 else host.get_geometry()
        xtest.fake_input(d,X.MotionNotify,x=g.x+x,y=g.y+y);d.sync()
        def moved():
            frame=chrome_frame()
            return frame if frame and frame[0]>settled[0] and abs(frame[1]-x)<=1 and abs(frame[2]-y)<=1 and frame[3:]==(0,0) else None
        hover=wait(moved,"egui pointer movement "+name,seconds=10)
        chooser_name=name[5:] if name.startswith("open_") else None
        def chooser_response(frame,phase):
            rows=read("chooser-input").splitlines()
            if not rows or rows[0]!=str(frame[0]):return False
            for row in rows[1:]:
                fields=row.split()
                if len(fields)==4 and fields[0]==chooser_name:
                    return fields[phase]=="1"
            return False
        if chooser_name:
            # Confirm actual widget hit testing, not just a pointer position.
            # A changing panel can have correct coordinates before its
            # response is eligible for interaction.
            def widget_hover():
                frame=chrome_frame()
                return frame if frame and frame[0]>=hover[0] and layout_position(name)==pos and chooser_response(frame,1) else None
            hover=wait(widget_hover,"actual chooser button hover "+name,seconds=10)
        hit=host.query_pointer()
        require(hit.same_screen and hit.child==X.NONE and abs(hit.win_x-x)<=1 and abs(hit.win_y-y)<=1 and layout_position(name)==pos,
                f"chrome pointer target {name}: child={hit.child} xy={hit.win_x},{hit.win_y} expected={x},{y}")
        index=3 if button==1 else 4
        xtest.fake_input(d,X.ButtonPress,button);d.sync()
        try:
            def pressed():
                frame=chrome_frame()
                return frame if frame and frame[0]>hover[0] and frame[index]==1 and abs(frame[1]-x)<=1 and abs(frame[2]-y)<=1 and (not chooser_name or chooser_response(frame,2)) else None
            down=wait(pressed,"egui button press "+name,seconds=10)
        finally:
            xtest.fake_input(d,X.ButtonRelease,button);d.sync()
        if terminal:
            # Exit preview is a terminal action: the host can destroy its
            # window before publishing another frame. Require the specific
            # real button admission plus clean process exit, not just any exit.
            require(proc.wait(timeout=30)==0,"installed preview exit code")
            require(read("ui-exit-admitted")=="accepted\n","actual Exit preview action admission")
            require(read("exit")=="clean\n","installed preview clean exit record")
            return
        def released():
            frame=chrome_frame()
            return frame if frame and frame[0]>down[0] and frame[index]==0 else None
        release=wait(released,"egui button release "+name,seconds=10)
        if chooser_name:
            # An accepted button closes its panel. The click response is
            # published on the accepting frame; persistent native admission
            # must still be verified separately by open_editor.
            require(chooser_response(release,3) or status()[0]==chooser_name,
                    "chooser release did not admit "+name+": "+repr(read("chooser-input")))
    def topology(active):
        name,peers=status()
        require(name==active,f"unexpected active {name}")
        top=[w.id for w in root.query_tree().children if w.get_attributes().map_state==X.IsViewable]
        if args.managed_x11:
            frame=host.query_tree().parent
            require(frame.id!=root.id,"actual window manager reparenting required")
            for _ in range(16):
                parent=frame.query_tree().parent
                if parent.id==root.id:break
                frame=parent
            else:raise RuntimeError("invalid managed host ancestry")
            require(frame.id in top,"managed host frame viewable")
            for xid,slot,_ in peers.values():
                require(xid not in top and slot not in top,"editor escaped managed host")
        else:require(top==[host.id],f"unexpected top-level windows {top}")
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
        # Wait for the chooser action to be admitted before waiting for native
        # startup. This distinguishes a missed UI click from a peer startup
        # failure; do not replay commands or relax any seven-engine assertion.
        # The click helper also requires native egui motion/down/up observation.
        wait(lambda:status()[0]==name or name in status()[1],"chooser accepted "+name,seconds=10)
        wait(lambda:status()[0]==name and status()[1].get(name,(0,0,0))[2]==1,"open "+name,seconds=110)
        time.sleep(.3);topology(name)
    def pointer_and_keys(name):
        state=ask("state");require(state[0]=="state","missing state")
        before_pointer,before_keys=int(state[2]),int(state[3])
        xid,slot,_=status()[1][name];g=root.translate_coords(host,0,0) if args.managed_x11 else host.get_geometry();s=d.create_resource_object("window",slot).get_geometry()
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
    def native_edit_chord(editor,expected,*names):
        # Keep modifiers physically down across an observed native frame.
        # No duplicate command retry or synthetic engine undo/redo.
        topology(editor)
        before=ask("probe")
        keys=[d.keysym_to_keycode(XK.string_to_keysym(n)) for n in names]
        require(all(keys) and len(keys)>=2,"valid native shortcut")
        held=[]
        try:
            for k in keys[:-1]:
                xtest.fake_input(d,X.KeyPress,k);held.append(k)
            d.sync()
            armed=wait(lambda:(v if int((v:=ask("probe"))[1])>int(before[1]) else None),
                       editor+" native modifier frame",seconds=10)
            topology(editor)
            xtest.fake_input(d,X.KeyPress,keys[-1]);held.append(keys[-1]);d.sync()
            down=wait(lambda:(v if int((v:=ask("probe"))[3])>int(armed[3]) else None),
                      editor+" native shortcut press",seconds=10)
        finally:
            for k in reversed(held):xtest.fake_input(d,X.KeyRelease,k)
            d.sync()
        wait(lambda:int(ask("probe")[3])>int(down[3]),editor+" native shortcut release",seconds=10)
        wait(lambda:ask("probe")[0]==expected,editor+" original "+expected+" pixels",seconds=20)
    def pointer_click(x,y):
        xtest.fake_input(d,X.MotionNotify,x=x,y=y)
        xtest.fake_input(d,X.ButtonPress,1)
        xtest.fake_input(d,X.ButtonRelease,1)
        d.sync()
    def menu_click(editor,command):
        xid=topology(editor)[editor][0]
        child=d.create_resource_object("window",xid)
        rect=child.get_geometry()
        pos=root.translate_coords(child,0,0)
        x,y=pos.x,pos.y
        require(x>=0 and y>=0 and x+rect.width<=d.screen().width_in_pixels
                and y+rect.height<=d.screen().height_in_pixels,
                f"{editor} native child lies outside the test display")
        def edit_title():
            # The original Edit menu follows File; a Film mode tab also says Edit.
            words=snapshot_words(x,y,min(650,rect.width),min(110,rect.height),11)
            points={(ex,ey) for label,ex,ey in words if label=="edit" and
                    any(f=="file" and 12<=ex-fx<=64 and abs(fy-ey)<=5 for f,fx,fy in words)}
            return next(iter(points)) if len(points)==1 else None
        ex,ey=wait(edit_title,f"{editor} rendered File/Edit menu titles",seconds=75)
        def popup_row():
            left=max(x,ex-40)
            top=ey+8
            words=snapshot_words(left,top,min(360,x+rect.width-left),min(250,y+rect.height-top),11)
            points={(wx,wy) for label,wx,wy in words if label==command and abs(wx-ex)<=130}
            return next(iter(points)) if len(points)==1 else None
        require(not popup_row(),f"{editor} {command} was already visible before opening Edit")
        pointer_click(ex,ey)
        mx,my=wait(popup_row,f"{editor} visible Edit > {command}",seconds=75)
        pointer_click(mx,my)
        wait(lambda:ask("probe")[0]==command,f"{editor} pointer {command} changed content",seconds=20)
        wait(lambda:not popup_row(),f"{editor} Edit menu closed after {command}",seconds=75)
        topology(editor)
        print(f"MOSAIC_R12_ORIGINAL_MENU_CLICK_PASS {editor} {command} title={ex},{ey} row={mx},{my}",flush=True)
    def finish(name):
        require(ask("finish")[0]=="saved",name+" fixture save")
        wait(lambda:name not in status()[1],"acknowledged close "+name)
        directory=read("directory-"+name).strip()
        require(directory==name or (directory.startswith(name+"-") and directory[len(name)+1:].isdigit()),"invalid attempt directory")
        require((base/directory/"exit").read_text()=="clean\n","missing peer shutdown ack")
        print("MOSAIC_R12_WORKSPACE_PASS",name,flush=True)
    def protect_draft():
        if args.auto_draft:
            click("ui_auto_draft")
            wait(lambda:read("ui-auto-draft-status")=="armed\n","explicit auto opt-in")
            wait(lambda:read("ui-auto-draft-status")=="protected\n","automatic native capture",seconds=45)
            click("ui_auto_draft")
            wait(lambda:read("ui-auto-draft-status")=="off\n","auto protection disabled")
        else:
            click("ui_photo_draft")
            wait(lambda:read("ui-draft-status")=="protected\n","explicit native capture")
    try:
        host=d.create_resource_object("window",int(wait(lambda:read("root"),"Rust root handle")))
        wait(lambda:bool(read("layout")),"Rust host layout")
        # The host publishes layout during its first frame, before the X11 window is mapped.
        # Wait for the real mapping acknowledgment, not merely a metadata record.
        wait(lambda:host.get_attributes().map_state==X.IsViewable,"viewable Rust host before any topology assertion")
        if args.managed_x11:
            wait(lambda:host.query_tree().parent.id!=root.id,"window manager reparented host")
            subprocess.run(["xdotool","windowactivate","--sync",str(host.id)],check=True,timeout=10)
            topology("home")
            if args.native_editor_clipboard:
                import json
                (base/"qa-lifecycle-fixture").write_text("private synthetic native clipboard proof\n")
                def evidence(folder):
                    require(ask("recovery_evidence")[0]=="recovery_observed","native Design document observation")
                    ticket=(folder/"recovery-evidence").read_text().strip()
                    require(ticket.isdecimal(),"native evidence sequence")
                    return json.loads((folder/("recovery-evidence-"+ticket+".bin")).read_bytes())
                def seed(value):
                    subprocess.run(["xclip","-selection","clipboard","-in"],input=value.encode(),stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=True,timeout=10)
                    require(subprocess.check_output(["xclip","-selection","clipboard","-out"],timeout=10)==value.encode(),"independent X11 clipboard")
                def paste(value):
                    topology("designcraft")
                    seed(value)
                    subprocess.run(["xdotool","key","--clearmodifiers","ctrl+v"],check=True,timeout=10)
                def stories(folder,expected):
                    return sorted(v["preview"] for v in evidence(folder))==sorted(expected)
                open_editor("designcraft")
                source=base/"designcraft"
                require(evidence(source)==[],"fresh Design has no native stories")
                text="Mosaic native clipboard \u03a9 \u0dc3"
                paste(text)
                wait(lambda:stories(source,[text]),"actual native Design story from OS paste",seconds=30)
                require(ask("state")[-2]=="1","native document dirty after paste")
                before=evidence(source)
                # Exercise actual focus transition while clipboard is owned externally.
                open_editor("photocraft")
                require(ask("edit")[-2:]==["1","1"],"separate dirty Photo")
                second="Mosaic second native story \u00e9"
                seed(second)
                select("designcraft")
                require(evidence(source)==before,"no paste or mutation on workspace activation")
                paste(second)
                wait(lambda:stories(source,[text,second]),"second actual native story",seconds=30)
                final=evidence(source)
                require(ask("state")[-2]=="1","clipboard content remains unsaved")
                protect_draft()
                copies=list(base.glob("qa-designcraft-draft-*/*.designcraft"))
                require(len(copies)==1,"one confirmed clipboard draft")
                cp=copies[0];payload=cp.read_bytes()
                require(payload and evidence(source)==final,"native draft preserves actual clipboard stories")
                require(ask("crash")==["lost"],"actual dirty Design peer loss")
                wait(lambda:layout_position("retry") is not None,"Design retry")
                click("retry")
                wait(lambda:status()[1].get("designcraft",(0,0,0))[2]==1,"fresh Design peer",seconds=110)
                fresh=base/"designcraft-2"
                require(evidence(fresh)==[],"fresh Design has no implicit old content")
                click("ui_recover_other");wait(lambda:read("ui-designcraft-recovery-status")=="copied\n","explicit recovered native Design draft")
                recovered=fresh/"recovered.designcraft"
                require(recovered.read_bytes()==payload,"exact recovered draft bytes")
                # Use the existing native fixture save path for the independent
                # current document before opening the recovered copy.
                require(ask("m1_edit")[0]=="m1_edited","separate fresh Design edit")
                require(ask("m1_save")[0]=="m1_saved" and ask("state")[-2]=="0","separate native Design save")
                click("ui_file_open");click("ui_file_choice_recovered.designcraft");click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="opened\n","actual recovered native Design reopen")
                require(evidence(fresh)==final and ask("state")[-2]=="0","exact original native stories recovered")
                click("ui_close_document");wait(lambda:read("ui-document-close-status")=="closed\n","Design close")
                click("ui_close_workspace");wait(lambda:"designcraft" not in status()[1] and read("ui-close-status")=="closed\n","Design workspace closed")
                if status()[0]!="photocraft":select("photocraft")
                require(ask("state")[-2]=="1" and ask("probe")[0]=="redo","Photo edit retained")
                click("ui_file_save");click("ui_file_confirm");wait(lambda:read("ui-file-status")=="saved\n","native Photo save")
                click("ui_close_document");wait(lambda:read("ui-document-close-status")=="closed\n","Photo close")
                click("ui_close_workspace");wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n","Photo workspace closed")
                click("ui_exit_preview",terminal=True)
                require(cp.read_bytes()==payload and recovered.read_bytes()==payload,"recovery files retained")
                print("MOSAIC_M13E_NATIVE_DESIGN_CLIPBOARD_PASS",flush=True)
                return
            if args.clipboard_text:
                open_editor("photocraft")
                require(ask("edit")[-2:]==["1","1"],"actual dirty native Photo")
                def set_clipboard(value):
                    subprocess.run(["xclip","-selection","clipboard","-in"],input=value.encode(),stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=True,timeout=10)
                    require(subprocess.check_output(["xclip","-selection","clipboard","-out"],timeout=10)==value.encode(),"actual X11 clipboard ownership")
                def paste(value):
                    set_clipboard(value)
                    subprocess.run(["xdotool","key","--clearmodifiers","ctrl+a","ctrl+v"],check=True,timeout=10)
                    time.sleep(.3)
                    # Read back from the actual focused text widget via native copy,
                    # not an IPC observation or direct edit of host state.
                    set_clipboard("Mosaic independent clipboard sentinel")
                    subprocess.run(["xdotool","key","--clearmodifiers","ctrl+a","ctrl+c"],check=True,timeout=10)
                    wait(lambda:subprocess.check_output(["xclip","-selection","clipboard","-out"],timeout=5)==value.encode(),"native clipboard text round trip")
                click("ui_file_save");click("ui_file_name")
                require(d.get_input_focus().focus.id==host.id,"host text focus, not native editor")
                # Unicode transport does not imply acceptance as a portable filename.
                paste("mosaic-\u03a9-\u0dc3.pcraft")
                click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="invalid\n","Unicode filename rejected by existing portable boundary")
                require(ask("state")[-2]=="1","invalid input did not save original")
                click("ui_file_save");click("ui_file_name")
                paste("../escape.pcraft")
                click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="invalid\n","clipboard traversal refused")
                require(not (base/"escape.pcraft").exists(),"no escaped write")
                click("ui_file_save");click("ui_file_name")
                paste("clipboard-native.pcraft")
                # Actual keyboard selection/replacement, preserving the filename suffix.
                subprocess.run(["xdotool","key","--clearmodifiers","ctrl+a"],check=True,timeout=10)
                subprocess.run(["xdotool","type","--clearmodifiers","keyboard-native.pcraft"],check=True,timeout=10)
                click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="saved\n","keyboard filename native save")
                saved=base/"photocraft/keyboard-native.pcraft"
                payload=saved.read_bytes()
                require(payload and not (base/"photocraft/clipboard-native.pcraft").exists(),"exact typed filename used")
                require(ask("state")[-2]=="0","native save acknowledged")
                click("ui_file_open");click("ui_file_choice_keyboard-native.pcraft");click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="opened\n","native reopen of keyboard named file")
                require(ask("probe")[0]=="redo" and saved.read_bytes()==payload,"native pixels and bytes preserved")
                click("ui_close_document");wait(lambda:read("ui-document-close-status")=="closed\n","native document close")
                click("ui_close_workspace");wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n","native workspace close")
                click("ui_exit_preview",terminal=True)
                require(saved.read_bytes()==payload,"saved native bytes retained")
                print("MOSAIC_M13E_CLIPBOARD_KEYBOARD_PASS",flush=True)
                return
            open_editor("photocraft");pointer_and_keys("photocraft")
            require(ask("edit")[-2:]==["1","1"],"actual Photo edit")
            open_editor("filmcraft");pointer_and_keys("filmcraft")
            require(ask("edit")[-2:]==["1","1"],"actual Film edit")
            select("photocraft");require(ask("state")[-2]=="1","Photo dirty state survives managed switching")
            select("filmcraft");require(ask("state")[-2]=="1","Film dirty state survives managed switching")
            # Another real X11 client takes focus. Mosaic must not reclaim it
            # merely because an inactive peer exits or focus is pending.
            other=root.create_window(20,20,240,120,0,X.CopyFromParent,X.InputOutput,X.CopyFromParent,background_pixel=0x334455)
            other.set_wm_name("Mosaic managed focus control");other.map();d.sync()
            wait(lambda:other.get_attributes().map_state==X.IsViewable,"unrelated managed window")
            subprocess.run(["xdotool","windowactivate","--sync",str(other.id)],check=True,timeout=10)
            wait(lambda:d.get_input_focus().focus.id==other.id,"external application focus")
            time.sleep(.6)
            require(d.get_input_focus().focus.id==other.id,"no unsolicited focus transfer")
            other.destroy();d.sync()
            subprocess.run(["xdotool","windowactivate","--sync",str(host.id)],check=True,timeout=10)
            # Visible tab action explicitly restores native focus.
            click("tab_photocraft");wait(lambda:status()[0]=="photocraft","managed reactivation");time.sleep(.3);topology("photocraft")
            for name in ("photocraft","filmcraft"):
                if status()[0]!=name:select(name)
                click("ui_file_save");click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="saved\n","managed native save "+name)
                if name=="photocraft":
                    click("ui_close_document");wait(lambda:read("ui-document-close-status")=="closed\n","managed Photo close")
                click("ui_close_workspace");wait(lambda:name not in status()[1] and read("ui-close-status")=="closed\n","managed peer close")
                require(read(name+"/exit")=="clean\n","native clean exit")
            click("ui_exit_preview",terminal=True)
            print("MOSAIC_M13E_MANAGED_X11_NATIVE_PASS",flush=True)
            return
        if args.photo_draft:
            (base/"qa-lifecycle-fixture").write_text("private Photo draft evidence only\n")
            def pixels(folder):
                require(ask("recovery_evidence")[0]=="recovery_observed","actual native Photo pixels")
                ticket=(folder/"recovery-evidence").read_text().strip()
                require(ticket.isdecimal(),"native evidence sequence")
                return (folder/("recovery-evidence-"+ticket+".bin")).read_bytes()
            open_editor("photocraft")
            old=base/"photocraft"
            blank=pixels(old)
            click("ui_photo_draft")
            wait(lambda:read("ui-draft-status")=="refused\n","clean draft refused")
            require(ask("edit")[-2:]==["1","1"],"actual unsaved native edits")
            edited=pixels(old)
            require(edited!=blank,"distinct actual draft pixels")
            tabs=read("photocraft/native-tabs")
            protect_draft()
            checkpoints=list(base.glob("qa-photo-draft-*/*.pcraft"))
            require(len(checkpoints)==1,"one confirmed draft checkpoint")
            checkpoint=checkpoints[0];payload=checkpoint.read_bytes()
            require(payload and pixels(old)==edited and ask("state")[-2]=="1" and read("photocraft/native-tabs")==tabs,"draft retains unsaved native identity and pixels")
            require(not (old/"live-save.pcraft").exists(),"no normal save")
            click("ui_close_document");wait(lambda:read("ui-document-close-status")=="dirty\n","draft cannot authorize dirty close")
            require(ask("crash")==["lost"],"actual dirty Photo peer loss")
            wait(lambda:layout_position("retry") is not None,"dirty peer retry")
            require(read("ui-recovery-status")=="available\n" and checkpoint.read_bytes()==payload and not (old/"exit").exists(),"confirmed draft survives actual crash")
            click("retry")
            wait(lambda:status()[1].get("photocraft",(0,0,0))[2]==1,"fresh Photo",seconds=110)
            fresh=base/"photocraft-2"
            require(pixels(fresh)==blank,"fresh native document does not silently restore")
            click("ui_recover_photo")
            wait(lambda:read("ui-recovery-status")=="copied\n","explicit draft recovery")
            recovered=fresh/"recovered.pcraft"
            require(recovered.read_bytes()==payload and pixels(fresh)==blank,"copy preserves fresh content")
            click("ui_recover_photo");wait(lambda:read("ui-recovery-status")=="exists\n","draft collision refusal")
            # Save the fresh blank native document separately, then reopen.
            click("ui_file_save");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="saved\n","separate fresh save")
            click("ui_file_open");click("ui_file_choice_recovered.pcraft");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="opened\n","native draft reopen")
            require(pixels(fresh)==edited and ask("state")[-2]=="0","actual lost unsaved pixels recovered")
            click("ui_close_document");wait(lambda:read("ui-document-close-status")=="closed\n","draft recovered document close")
            click("ui_close_workspace");wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n","draft recovered peer close")
            click("ui_exit_preview",terminal=True)
            require(checkpoint.read_bytes()==payload and recovered.read_bytes()==payload,"draft bytes retained")
            print("MOSAIC_M13D_AUTO_DRAFT_PASS photocraft" if args.auto_draft else "MOSAIC_M13D_EXPLICIT_UNSAVED_PHOTO_DRAFT_PASS",flush=True)
            return
        if args.remaining_recovery:
            name=args.remaining_recovery
            require(status()==("home",{}),"fresh installed recovery session")
            (base/"qa-lifecycle-fixture").write_text("synthetic native recovery only\n")
            def evidence(directory):
                response=ask("recovery_evidence")
                require(response[0]=="recovery_observed","actual native observation "+name)
                ticket=(directory/"recovery-evidence").read_text().strip()
                require(ticket.isdecimal(),"sequence-bound native evidence")
                result=(directory/("recovery-evidence-"+ticket+".bin")).read_bytes()
                require(0<len(result)<=4*1024*1024,"bounded native evidence")
                return result
            def equal_evidence(actual,expected,label):
                require(actual==expected,f"{label}: actual={hashlib.sha256(actual).hexdigest()} ({len(actual)} bytes), expected={hashlib.sha256(expected).hexdigest()} ({len(expected)} bytes)")
            open_editor(name)
            require(ask("m1_edit")[0]=="m1_edited" and ask("probe")[0]=="redo","actual native edited content "+name)
            source_evidence=evidence(base/name)
            light=name=="lightcraft";design=name=="designcraft";draft=args.draft_recovery
            filename={"vectorcraft":"live-save.vectorcraft","effectcraft":"live-save.ecproj","designcraft":"live-copy.designcraft","pdfcraft":"live-save.pdf","lightcraft":"catalog/catalog.snap"}[name]
            if draft:
                tabs=read(name+"/native-tabs") if name!="effectcraft" and not light else None
                if not light: require(ask("state")[-2]=="1","actual dirty source before draft")
                protect_draft()
                copies=list(base.glob("qa-"+name+"-draft-*/catalog.snap" if light else "qa-"+name+"-draft-*/*"+pathlib.Path(filename).suffix))
                require(len(copies)==1,"single draft checkpoint")
                checkpoint=copies[0]
                if light:
                    stages=list((base/name).glob("draft-*.catalog"))
                    require(len(stages)==1,"independent native journal stage")
                    original=stages[0]/"catalog.snap"
                    journal=(checkpoint.parent/"catalog.log").read_bytes()
                    require(journal and (stages[0]/"catalog.log").read_bytes()==journal,"nonempty journal copied")
                    require(not (checkpoint.parent/"catalog.lock.owner").exists(),"journal checkpoint excludes native lock")
                    require(not list(base.glob("qa-lightcraft-checkpoint-*")),"no ordinary compacted checkpoint")
                else:
                    original=base/name/checkpoint.name
                    require(not (base/name/filename).exists(),"no ordinary save")
                    require(ask("state")[-2]=="1" and (tabs is None or read(name+"/native-tabs")==tabs),"draft preserves dirty source identity")
                    click("ui_close_workspace" if name=="effectcraft" else "ui_close_document")
                    wait(lambda:read("ui-close-status" if name=="effectcraft" else "ui-document-close-status")=="dirty\n","draft cannot authorize dirty close")
            else:
                click("ui_file_save");click("ui_file_confirm")
                wait(lambda:read("ui-file-status")==("flushed\n" if light else "copied\n" if design else "saved\n"),"native publication "+name)
                record=read("ui-"+name+"-checkpoint-status").split()
                require(len(record)==2 and record[0]=="saved","acknowledged checkpoint "+name)
                checkpoint=base/record[1]
                original=base/name/filename
                require((checkpoint.parent/"checkpoint.ready").is_file(),"checkpoint receipt "+name)
            payload=checkpoint.read_bytes()
            require(original.read_bytes()==payload and original.stat().st_ino!=checkpoint.stat().st_ino,"independent checkpoint "+name)
            if light:
                require(not (checkpoint.parent/"catalog.lock.owner").exists() and ((checkpoint.parent/"catalog.log").exists()==draft),"catalog copy excludes lock; journal only in journal mode")
            elif design or draft:
                require(ask("state")[-2]=="1","copy does not acknowledge original save")
            else:
                require(ask("state")[-2]=="0","native clean save "+name)
            equal_evidence(evidence(base/name),source_evidence,"native content retained after publication "+name)
            require(ask("crash")==["lost"],"actual peer loss "+name)
            wait(lambda:layout_position("retry") is not None,"retry after loss "+name)
            key="ui-"+name+"-recovery-status"
            require(read(key)=="available\n" and not (base/name/"exit").exists(),"recovery available without false clean exit")
            require(original.read_bytes()==payload and checkpoint.read_bytes()==payload,"crash preserved files "+name)
            if light:
                click("ui_recover_light")
                wait(lambda:status()[1].get(name,(0,0,0))[2]==1,"native recovered catalog peer",seconds=110)
                fresh=base/(name+"-2")
                require(read("directory-"+name)==name+"-2" and (fresh/"recovered-catalog").is_file(),"explicit new catalog recovery")
                equal_evidence(evidence(fresh),source_evidence,"actual recovered catalog photo IDs and exposures")
                require(ask("state")[-2]=="0","native restored catalog clean")
                require((fresh/"catalog/catalog.lock.owner").is_file(),"new catalog has its own native lock")
                click("ui_close_workspace")
                wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n","recovered catalog close")
                require(not (fresh/"catalog/catalog.lock.owner").exists(),"new lock released")
            else:
                click("retry")
                wait(lambda:status()[1].get(name,(0,0,0))[2]==1,"fresh native peer "+name,seconds=110)
                fresh=base/(name+"-2")
                require(read("directory-"+name)==name+"-2","new attempt "+name)
                extension=pathlib.Path(filename).suffix
                recovered=fresh/("recovered"+extension)
                require(not recovered.exists(),"no implicit recovery")
                # Establish an actual dirty fixture and a known independent
                # content oracle before copying, never discard it implicitly.
                require(ask("m1_edit")[0]=="m1_edited" and ask("probe")[0]=="redo","fresh native content "+name)
                xid=status()[1][name][0]
                before=read(name+"-2/native-tabs")
                fresh_evidence=evidence(fresh)
                click("ui_recover_other")
                wait(lambda:read(key)=="copied\n","explicit recovery copy "+name)
                require(recovered.read_bytes()==payload and recovered.stat().st_ino!=checkpoint.stat().st_ino,"recovered copy exact bytes")
                require(ask("probe")[0]=="redo" and ask("state")[-2]=="1" and read(name+"-2/native-tabs")==before,"dirty current native content preserved")
                equal_evidence(evidence(fresh),fresh_evidence,"copy retains fresh native content "+name)
                click("ui_recover_other")
                wait(lambda:read(key)=="exists\n","recovery collision refused")
                require(recovered.read_bytes()==payload,"no overwrite")
                click("ui_file_open");click("ui_file_choice_"+recovered.name);click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="dirty\n","dirty recovery reopen refused")
                require(ask("probe")[0]=="redo","dirty refusal preserves content")
                equal_evidence(evidence(fresh),fresh_evidence,"dirty refusal retains fresh native content "+name)
                if design:
                    require(ask("m1_save")[0]=="m1_saved" and ask("state")[-2]=="0","separate Design fixture-only original save")
                else:
                    click("ui_file_save");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="saved\n","separate fresh save")
                equal_evidence(evidence(fresh),fresh_evidence,"separate fresh save preserves native content "+name)
                click("ui_file_open");click("ui_file_choice_"+recovered.name);click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="opened\n","actual native recovery reopen "+name)
                equal_evidence(evidence(fresh),source_evidence,"actual recovered original native content "+name)
                require(ask("state")[-2]=="0","native recovered clean state "+name)
                require(status()[1][name][0]==xid,"same fresh native peer "+name)
                if name!="effectcraft":
                    wait(lambda:read(name+"-2/native-tabs").strip()!=before.strip(),"replacement native identity "+name)
                if name!="effectcraft":
                    click("ui_close_document")
                    wait(lambda:read("ui-document-close-status")=="closed\n","recovered document close")
                click("ui_close_workspace")
                wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n","recovered workspace close")
                require(recovered.read_bytes()==payload,"recovered document unchanged")
            require(read(name+"-2/exit")=="clean\n","recovered peer clean exit")
            click("ui_exit_preview",terminal=True)
            require(original.read_bytes()==payload and checkpoint.read_bytes()==payload,"original and checkpoint retained after host exit")
            if light and draft:
                require((checkpoint.parent/"catalog.log").read_bytes()==journal and (original.parent/"catalog.log").read_bytes()==journal,"journal sources retained")
            print("MOSAIC_M13D_AUTO_DRAFT_PASS" if args.auto_draft else "MOSAIC_M13D_CATALOG_JOURNAL_PASS" if light and draft else "MOSAIC_M13D_UNSAVED_DRAFT_PASS" if draft else "MOSAIC_M13D_SAVED_RECOVERY_PASS",name,flush=True)
            return
        if args.film_recovery:
            require(status()==("home",{}),"fresh installed Film recovery session")
            open_editor("filmcraft")
            require(ask("edit")[-2:]==["1","1"] and ask("probe")[0]=="redo","actual native Film timeline marker")
            if args.draft_recovery:
                require(ask("state")[-2]=="1","actual dirty Film source")
                protect_draft()
                copies=list(base.glob("qa-film-draft-*/*.fcproj"))
                require(len(copies)==1,"single Film draft")
                checkpoint=copies[0];original=base/"filmcraft"/checkpoint.name
                require(not (base/"filmcraft/live-save.fcproj").exists(),"no ordinary Film save")
                require(ask("probe")[0]=="redo" and ask("state")[-2]=="1","Film draft retains dirty marker")
                click("ui_close_workspace")
                wait(lambda:read("ui-close-status")=="dirty\n","Film draft cannot authorize dirty close")
            else:
                click("ui_file_save");click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="saved\n","Film native save")
                record=read("ui-film-checkpoint-status").split()
                require(len(record)==2 and record[0]=="saved","Film checkpoint acknowledged")
                checkpoint=base/record[1]
                original=base/"filmcraft/live-save.fcproj"
                receipt=(checkpoint.parent/"checkpoint.ready").read_text()
                require(receipt==f"MOSAIC_FILM_CHECKPOINT 1 live-save.fcproj {original.stat().st_size}\n","Film checkpoint receipt")
            payload=original.read_bytes()
            require(checkpoint.read_bytes()==payload and checkpoint.stat().st_ino!=original.stat().st_ino,"independent Film checkpoint")
            require(ask("crash")==["lost"],"actual Film peer loss")
            wait(lambda:layout_position("retry") is not None,"Film retry after loss")
            require(read("ui-film-recovery-status")=="available\n" and not (base/"filmcraft/exit").exists(),"lost Film checkpoint, no false clean exit")
            require(checkpoint.read_bytes()==payload and original.read_bytes()==payload,"Film loss retains both files")
            click("retry")
            wait(lambda:status()[1].get("filmcraft",(0,0,0))[2]==1,"fresh Film peer",seconds=110)
            fresh=base/"filmcraft-2";require(read("directory-filmcraft")=="filmcraft-2","new Film generation")
            fresh_xid=status()[1]["filmcraft"][0]
            require(ask("probe")[0]=="undo","fresh Film timeline has no old marker")
            require(not (fresh/"recovered.fcproj").exists(),"no silent recovery")
            # A new sequence/project may be dirty; explicitly save it first.
            click("ui_recover_film")
            wait(lambda:read("ui-film-recovery-status")=="copied\n","explicit Film recovery copy")
            recovered=fresh/"recovered.fcproj"
            require(recovered.read_bytes()==payload and recovered.stat().st_ino!=checkpoint.stat().st_ino,"exact independent Film recovery copy")
            require(ask("probe")[0]=="undo","copy does not replace fresh timeline")
            click("ui_recover_film")
            wait(lambda:read("ui-film-recovery-status")=="exists\n","Film recovery collision refusal")
            require(recovered.read_bytes()==payload,"Film recovery no overwrite")
            # Save the separate current project regardless of initial dirty
            # state. Its marker-free timeline must survive the save.
            click("ui_file_save");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="saved\n","separate fresh Film save")
            fresh_saved=fresh/"live-save.fcproj";fresh_bytes=fresh_saved.read_bytes()
            require(ask("probe")[0]=="undo" and ask("state")[-2]=="0" and fresh_bytes!=payload,"distinct clean fresh timeline")
            click("ui_file_open");click("ui_file_choice_recovered.fcproj");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="opened\n","actual recovered Film project reopen")
            require(ask("probe")[0]=="redo" and ask("state")[-2]=="0" and status()[1]["filmcraft"][0]==fresh_xid,"original native marker restored in new Film peer")
            click("ui_close_workspace")
            wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n","recovered Film native project close")
            require(read("filmcraft-2/exit")=="clean\n","fresh Film clean exit")
            click("ui_exit_preview",terminal=True)
            require(original.read_bytes()==payload and checkpoint.read_bytes()==payload and recovered.read_bytes()==payload and fresh_saved.read_bytes()==fresh_bytes,"all Film files retained after host exit")
            print("MOSAIC_M13D_AUTO_DRAFT_PASS filmcraft" if args.auto_draft else "MOSAIC_M13D_FILM_UNSAVED_DRAFT_PASS" if args.draft_recovery else "MOSAIC_M13D_FILM_SAVED_RECOVERY_PASS",flush=True)
            return
        if args.host_draft_engine:
            name=args.host_draft_engine;film=name=="filmcraft";light=name=="lightcraft";design=name=="designcraft"
            kind="film" if film else name
            ext={"filmcraft":".fcproj","vectorcraft":".vectorcraft","effectcraft":".ecproj","designcraft":".designcraft","pdfcraft":".pdf","lightcraft":".snap"}[name]
            key="ui-"+kind+"-recovery-status"
            (base/"qa-lifecycle-fixture").write_text("private host draft recovery\n")
            def observed(folder):
                if film:return ask("probe")[0].encode()
                require(ask("recovery_evidence")[0]=="recovery_observed","actual native content")
                ticket=(folder/"recovery-evidence").read_text().strip()
                require(ticket.isdecimal(),"native evidence ticket")
                return (folder/("recovery-evidence-"+ticket+".bin")).read_bytes()
            require(status()==("home",{}),"fresh installed host")
            if args.host_crash_source:
                open_editor(name)
                if film:require(ask("edit")[-2:]==["1","1"],"actual Film edit")
                else:require(ask("m1_edit")[0]=="m1_edited","actual native edit")
                require(ask("probe")[0]=="redo","edited native content")
                source=observed(base/name)
                (base/"qa-host-native-evidence.bin").write_bytes(source)
                protect_draft()
                receipts=list(base.glob("qa-"+kind+"-draft-*/draft.ready"))
                require(len(receipts)==1,"durable typed receipt")
                leaf=receipts[0].read_text().split()[3]
                cp=receipts[0].parent/leaf;payload=cp.read_bytes()
                require(payload and observed(base/name)==source,"native content preserved")
                if not light:require(ask("state")[-2]=="1","dirty source remains unsaved")
                journal=(cp.parent/"catalog.log").read_bytes() if light else None
                os.killpg(proc.pid,signal.SIGKILL)
                require(proc.wait(timeout=15)==-signal.SIGKILL,"actual host and peer process group loss")
                require(not (base/"exit").exists() and not (base/name/"exit").exists(),"no false clean exit")
                require(cp.read_bytes()==payload and (not light or (cp.parent/"catalog.log").read_bytes()==journal),"confirmed source retained")
                print("MOSAIC_M13D_NATIVE_HOST_DRAFT_CRASH_PASS",name,flush=True)
                return
            require(read(key)=="available\n","explicit launcher admission")
            staged=base/("qa-"+kind+"-draft-restart")
            require((staged/("catalog.snap" if light else "recovery"+ext)).read_bytes()==checkpoint_bytes,"exact admitted copy")
            if light:
                journal=(checkpoint.parent/"catalog.log").read_bytes()
                require((staged/"catalog.log").read_bytes()==journal,"exact admitted journal")
                click("ui_recover_light")
                wait(lambda:status()[1].get(name,(0,0,0))[2]==1,"explicit new catalog",seconds=110)
                require((base/name/"recovered-catalog").is_file(),"new catalog admission")
            else:
                open_editor(name)
                if film:require(ask("probe")[0]=="undo","fresh marker-free Film")
                else:require(ask("m1_edit")[0]=="m1_edited","fresh dirty native document")
                before=observed(base/name)
                action="ui_recover_film" if film else "ui_recover_other"
                click(action);wait(lambda:read(key)=="copied\n","explicit native recovery copy")
                recovered=base/name/("recovered"+ext)
                require(recovered.read_bytes()==checkpoint_bytes and observed(base/name)==before,"copy preserves current content")
                click(action);wait(lambda:read(key)=="exists\n","collision refused")
                if ask("state")[-2]=="1":
                    click("ui_file_open");click("ui_file_choice_"+recovered.name);click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="dirty\n","dirty reopen refused")
                if design:require(ask("m1_save")[0]=="m1_saved","fresh Design saved separately")
                else:
                    click("ui_file_save");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="saved\n","separate fresh native save")
                click("ui_file_open");click("ui_file_choice_"+recovered.name);click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="opened\n","actual native reopen")
            require(observed(base/name)==(old/"qa-host-native-evidence.bin").read_bytes(),"exact native recovery evidence")
            require(ask("state")[-2]=="0","recovered native clean state")
            if name in ("vectorcraft","designcraft","pdfcraft"):
                click("ui_close_document");wait(lambda:read("ui-document-close-status")=="closed\n","native document close")
            click("ui_close_workspace")
            wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n","native workspace close")
            require(read(name+"/exit")=="clean\n","clean new peer exit")
            click("ui_exit_preview",terminal=True)
            require(checkpoint.read_bytes()==checkpoint_bytes and not (old/"exit").exists(),"old source retained")
            if light:require((checkpoint.parent/"catalog.log").read_bytes()==journal,"source journal retained")
            print("MOSAIC_M13D_NATIVE_HOST_DRAFT_RESTART_PASS",name,flush=True)
            return
        if args.host_crash_source:
            require(status()==("home",{}),"fresh crash source host")
            open_editor("photocraft")
            require(ask("edit")[-2:]==["1","1"],"actual source native edit")
            if args.host_crash_draft:
                (base/"qa-lifecycle-fixture").write_text("private host draft recovery\n")
                require(ask("recovery_evidence")[0]=="recovery_observed","actual unsaved native source pixels")
                ticket=(base/"photocraft/recovery-evidence").read_text().strip()
                require(ticket.isdecimal(),"native evidence ticket")
                source_pixels=(base/"photocraft"/("recovery-evidence-"+ticket+".bin")).read_bytes()
                (base/"qa-host-draft-pixels.bin").write_bytes(source_pixels)
                click("ui_photo_draft")
                wait(lambda:read("ui-draft-status")=="protected\n","source unsaved draft confirmed")
                receipts=list(base.glob("qa-photo-draft-*/draft.ready"))
                require(len(receipts)==1,"one durable draft receipt")
                name=receipts[0].read_text().split()[2]
                checkpoint=receipts[0].parent/name
                original=base/"photocraft"/name
                require(not (base/"photocraft/live-save.pcraft").exists(),"no normal save")
                require(ask("state")[-2]=="1","actual unsaved state before host crash")
            else:
                click("ui_file_save");click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="saved\n","source native save")
                record=read("ui-checkpoint-status").split()
                require(len(record)==2 and record[0]=="saved","source checkpoint acknowledged")
                checkpoint=base/record[1]
                original=base/"photocraft/live-save.pcraft"
                require((checkpoint.parent/"checkpoint.ready").is_file(),"durable source receipt")
            payload=checkpoint.read_bytes()
            require(original.read_bytes()==payload and original.stat().st_ino!=checkpoint.stat().st_ino,"independent durable source")
            require(proc.poll() is None and ask("state")[-2]==("1" if args.host_crash_draft else "0"),"live host and expected native dirty state")
            # Kill the actual installed host and its isolated peer group.
            # No clean exit is inferred from forced termination.
            os.killpg(proc.pid,signal.SIGKILL)
            require(proc.wait(timeout=15)==-signal.SIGKILL,"actual host process crash")
            require(not (base/"exit").exists() and not (base/"photocraft/exit").exists(),"no false clean acknowledgment")
            require(original.read_bytes()==payload and checkpoint.read_bytes()==payload,"crash preserves both saved files")
            print("MOSAIC_M13D_ACTUAL_DIRTY_HOST_CRASH_PASS" if args.host_crash_draft else "MOSAIC_M13D_ACTUAL_HOST_CRASH_PASS",flush=True)
            return
        if args.host_crash_recover:
            require(status()==("home",{}) and read("ui-recovery-status")=="available\n","fresh host admits explicit saved checkpoint without opening editor")
            require((base/("qa-photo-draft-restart" if args.host_crash_draft else "qa-photo-restart")/"recovery.pcraft").read_bytes()==checkpoint_bytes,"launcher copy exact bytes")
            open_editor("photocraft")
            require(ask("edit")[-2:]==["1","1"],"fresh native fixture edit")
            require(ask("probe")[0]=="redo","known native baseline pixels")
            click("ui_recover_photo")
            wait(lambda:read("ui-recovery-status")=="copied\n","explicit recovery copy after host restart")
            recovered=base/"photocraft/recovered.pcraft"
            require(recovered.read_bytes()==checkpoint_bytes and ask("state")[-2]=="1","copy retains current dirty document")
            click("ui_file_open");click("ui_file_choice_recovered.pcraft");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="dirty\n","restart recovery refuses dirty reopen")
            click("ui_file_save");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="saved\n","fresh document saved separately")
            click("ui_file_open");click("ui_file_choice_recovered.pcraft");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="opened\n","actual native reopen after host restart")
            require(ask("probe")[0]=="redo" and ask("state")[-2]=="0","native recovered baseline pixels")
            if args.host_crash_draft:
                (base/"qa-lifecycle-fixture").write_text("private host draft recovery\n")
                require(ask("recovery_evidence")[0]=="recovery_observed","native reopened draft pixels")
                ticket=(base/"photocraft/recovery-evidence").read_text().strip()
                require(ticket.isdecimal(),"native recovered evidence ticket")
                require((base/"photocraft"/("recovery-evidence-"+ticket+".bin")).read_bytes()==(old/"qa-host-draft-pixels.bin").read_bytes(),"exact native source pixels after full host loss")
            click("ui_close_document");wait(lambda:read("ui-document-close-status")=="closed\n","recovered document close")
            click("ui_close_workspace");wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n","recovered peer close")
            click("ui_exit_preview",terminal=True)
            require(checkpoint.read_bytes()==checkpoint_bytes and recovered.read_bytes()==checkpoint_bytes and not (old/"exit").exists(),"old source unchanged after new host exit")
            print("MOSAIC_M13D_HOST_RESTART_DRAFT_PASS" if args.host_crash_draft else "MOSAIC_M13D_HOST_RESTART_RECOVERY_PASS",flush=True)
            return
        if args.qa_package:
            require(status()==("home",{}),"installed preview starts empty")
            open_editor("photocraft")
            xid=status()[1]["photocraft"][0]
            require(ask("edit")[-2:]==["1","1"],"dirty native document")
            click("ui_close_workspace");wait(lambda:read("ui-close-status")=="dirty\n","authoritative dirty refusal")
            require(status()[1]["photocraft"][0]==xid and ask("state")[-2:]==["1","1"],"dirty editor retained")
            click("ui_close_document");wait(lambda:read("ui-document-close-status")=="dirty\n","document close refuses dirty native document")
            require(status()[1]["photocraft"][0]==xid and ask("state")[-2:]==["1","1"],"dirty document close preserved native edits")
            # Use real visible picker controls in the installed preview. No
            # fixture save IPC is substituted for the actual picker action.
            invalid=base/"photocraft/invalid.pcraft";invalid.write_bytes(b"invalid synthetic Photo file")
            picker_keys=int(ask("state")[3])
            click("ui_file_save")
            wait(lambda:d.get_input_focus().focus.id==host.id,"picker owns native keyboard focus")
            click("ui_file_cancel")
            wait(lambda:d.get_input_focus().focus.id==xid,"cancel restores native Photo focus")
            require(int(ask("state")[3])==picker_keys,"picker does not forward native keys")
            require(read("ui-file-status")=="cancelled\n" and not (base/"photocraft/live-save.pcraft").exists(),"cancel has no save side effect")
            click("ui_file_open");click("ui_file_choice_invalid.pcraft");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="dirty\n","dirty reopen refused")
            require(ask("state")[-2:]==["1","1"],"dirty reopen preserved original native pixels")
            click("ui_file_save");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="saved\n","real UI native save")
            require(ask("state")[-2:]==["0","1"],"saved synthetic document")
            picker_saved=base/"photocraft/live-save.pcraft";picker_bytes=picker_saved.read_bytes()
            checkpoint_record=wait(lambda:read("ui-checkpoint-status").strip(),"acknowledged Photo checkpoint")
            require(checkpoint_record.startswith("saved "),"independent checkpoint publication")
            checkpoint=base/checkpoint_record.split(" ",1)[1]
            require(checkpoint.parent.parent==base and checkpoint.parent.name.startswith("qa-photo-checkpoint-") and checkpoint.name==picker_saved.name,"checkpoint path confinement")
            require(checkpoint.read_bytes()==picker_bytes and checkpoint.stat().st_ino!=picker_saved.stat().st_ino,"independent checkpoint bytes")
            require(checkpoint.parent.stat().st_mode & 0o077==0,"private checkpoint directory")
            click("ui_file_save");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="exists\n","picker save collision refused")
            require(picker_saved.read_bytes()==picker_bytes,"picker never overwrites saved bytes")
            click("ui_file_open");click("ui_file_choice_invalid.pcraft");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="failed\n","invalid native decode refused")
            require(ask("state")[-2:]==["0","1"],"failed decode preserves original native document")
            click("ui_file_open");click("ui_file_choice_live-save.pcraft");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="opened\n","real UI native reopen")
            require(ask("probe")[0]=="redo" and picker_saved.read_bytes()==picker_bytes,"native reopened pixels and saved bytes")
            require(status()[1]["photocraft"][0]==xid,"picker retains actual native workspace")
            print("MOSAIC_M13C_SCOPED_PHOTO_PICKER_PASS",flush=True)
            # Source is outside the editor directory, but inside the trusted
            # synthetic session. The host copies only after visible selection.
            inbox=base/"qa-photo-inbox";inbox.mkdir(mode=0o700)
            source=inbox/"imported.pcraft";source.write_bytes(picker_bytes)
            target=base/"photocraft/imported.pcraft"
            original_tabs=read("photocraft/native-tabs").strip()
            click("ui_import_photo");click("ui_import_choice_imported.pcraft");click("ui_import_cancel")
            require(read("ui-import-status")=="cancelled\n" and not target.exists(),"import cancellation has no side effect")
            click("ui_import_photo");click("ui_import_choice_imported.pcraft");click("ui_import_confirm")
            wait(lambda:read("ui-import-status")=="imported\n","explicit Photo import copy")
            require(target.read_bytes()==picker_bytes and source.read_bytes()==picker_bytes,"source and imported bytes match")
            require(read("photocraft/native-tabs").strip()==original_tabs and ask("probe")[0]=="redo","import did not open or replace document")
            click("ui_import_photo");click("ui_import_choice_imported.pcraft");click("ui_import_confirm")
            wait(lambda:read("ui-import-status")=="exists\n","import collision refused")
            require(target.read_bytes()==picker_bytes and source.read_bytes()==picker_bytes,"collision preserves both copies")
            click("ui_file_open");click("ui_file_choice_imported.pcraft");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="opened\n","separate explicit native open of imported copy")
            require(ask("probe")[0]=="redo" and ask("state")[-2]=="0" and status()[1]["photocraft"][0]==xid,"imported native pixels and same peer")
            print("MOSAIC_M13C_PRIVATE_PHOTO_IMPORT_PASS",flush=True)
            # Actual GTK system file chooser, not a scripted picker response.
            # Xvfb has no window manager: explicitly focus the visible dialog
            # using X11, then send real keyboard input.
            os_source=inbox/"proof.pcraft";os_source.write_bytes(picker_bytes)
            os_target=base/"photocraft/proof.pcraft"
            def os_dialog():
                click("ui_os_photo_dialog")
                wait(lambda:read("ui-os-dialog-status")=="selecting\n","system picker process admitted")
                def visible():
                    r=subprocess.run(["xdotool","search","--onlyvisible","--name","^Mosaic private Photo import$"],capture_output=True,text=True,timeout=5)
                    ids=r.stdout.split()
                    return ids[0] if r.returncode==0 and len(ids)==1 else None
                wid=wait(visible,"actual GTK chooser window")
                subprocess.run(["xdotool","windowfocus","--sync",wid],check=True,timeout=5)
                return wid
            os_dialog()
            subprocess.run(["xdotool","key","Escape"],check=True,timeout=5)
            wait(lambda:read("ui-os-dialog-status")=="cancelled\n","actual OS dialog cancel")
            require(not os_target.exists(),"system cancel does not import")
            wait(lambda:d.get_input_focus().focus.id==xid,"native focus restored after OS cancel")
            wid=os_dialog()
            window=d.create_resource_object("window",int(wid))
            def chooser_focused():
                try:
                    return window.get_attributes().map_state==X.IsViewable and d.get_input_focus().focus.id==int(wid)
                except Exception:
                    return False
            wait(chooser_focused,"mapped focused GTK dialog")
            def chooser_words():
                require(chooser_focused(),"GTK chooser must own focus during visual selection")
                g=window.get_geometry();pos=root.translate_coords(window,0,0)
                require(pos.x>=0 and pos.y>=0 and pos.x+g.width<=d.screen().width_in_pixels
                        and pos.y+g.height<=d.screen().height_in_pixels,"GTK chooser within private display")
                return snapshot_dialog_words(pos.x,pos.y,g.width,g.height)
            def visible_row():
                words=chooser_words()
                points={(x,y) for label,x,y in words if label=="proof.pcraft"}
                return next(iter(points)) if len(points)==1 else None
            def hit_dialog(x,y):
                require(chooser_focused(),"GTK dialog focus before physical click")
                xtest.fake_input(d,X.MotionNotify,x=x,y=y);d.sync()
                hit=root.query_pointer()
                require(hit.child!=X.NONE and hit.child.id==int(wid),"physical pointer over real GTK chooser")
            def dialog_selected():
                result=read("ui-os-dialog-status").strip()
                if result and result!="selecting":
                    require(result=="selection-processed","system picker outcome: "+result)
                    return True
                return False
            try:
                # Select the actual visible native file row rather than
                # guessing GTK's location-entry or keyboard focus semantics.
                x,y=wait(visible_row,"rendered GTK proof.pcraft file row",seconds=30)
                require(visible_row()==(x,y),"stable visible native file row")
                hit_dialog(x,y)
                subprocess.run(["xdotool","click","--repeat","2","--delay","120","1"],check=True,timeout=5)
                # A GTK implementation may select the file on double click
                # without accepting. Only then click its actual Open button.
                until=time.monotonic()+2
                while time.monotonic()<until and read("ui-os-dialog-status")=="selecting\n" and chooser_focused():
                    time.sleep(.1)
                if read("ui-os-dialog-status")=="selecting\n" and chooser_focused():
                    words=chooser_words()
                    points={(bx,by) for label,bx,by in words if label in ("open","select")}
                    require(len(points)==1,"unambiguous visible GTK Open/Select button")
                    bx,by=next(iter(points))
                    hit_dialog(bx,by);pointer_click(bx,by)
                wait(dialog_selected,"actual OS dialog selection")
            except Exception:
                print("OS dialog status:",repr(read("ui-os-dialog-status")),"import:",repr(read("ui-import-status")),"focus:",d.get_input_focus().focus,flush=True)
                if chooser_focused():
                    try:print("Rendered synthetic GTK labels:",chooser_words(),flush=True)
                    except Exception as capture_error:print("GTK diagnostic capture failed:",capture_error,flush=True)
                raise
            require(read("ui-import-status")=="imported\n" and os_target.read_bytes()==picker_bytes and os_source.read_bytes()==picker_bytes,"OS selected native copy and source integrity")
            require(ask("probe")[0]=="redo" and status()[1]["photocraft"][0]==xid,"system picker leaves original editor unchanged")
            require("MOSAIC_GTK_FOLDER_MATCH 1" in read("host.log"),"GTK helper confirmed native inbox folder")
            print("MOSAIC_M13C_OS_PHOTO_DIALOG_PASS",flush=True)
            click("ui_close_workspace");wait(lambda:read("ui-close-status")=="documents\n","clean open document refusal")
            require(status()[1]["photocraft"][0]==xid,"clean open session retained")
            # Actual Mosaic preview UI action; the peer executes the original
            # native close command only for a single, clean, saved fixture.
            saved=base/"photocraft/live-save.pcraft"
            saved_bytes=saved.read_bytes()
            require(bool(saved_bytes),"nonempty native saved document")
            click("ui_close_document")
            wait(lambda:read("ui-document-close-status")=="closed\n","native saved document close acknowledged")
            wait(lambda:read("photocraft/native-tabs").strip()=="-","native empty session after document close")
            require(status()[1]["photocraft"][0]==xid,"document close retained workspace")
            require(saved.read_bytes()==saved_bytes,"original saved bytes after native document close")
            click("ui_close_document");wait(lambda:read("ui-document-close-status")=="documents\n","empty session refuses document close")
            print("MOSAIC_M13_PREVIEW_PHOTO_DOCUMENT_CLOSE_PASS",flush=True)
            click("ui_close_workspace");wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n","acknowledged workspace close")
            require(read("photocraft/exit")=="clean\n","clean peer exit acknowledgment")
            require(saved.read_bytes()==saved_bytes,"saved native document bytes preserved after workspace close")
            # CI-only admission for the existing native edit/save proofs.
            # Closing below is always through the visible installed UI.
            (base/"qa-lifecycle-fixture").write_text("synthetic native edit/save acceptance only\n")
            retained=[(saved,saved_bytes),(source,picker_bytes),(target,picker_bytes),(os_source,picker_bytes),(os_target,picker_bytes),(checkpoint,picker_bytes)]
            for name,filename in (("vectorcraft","selected.vectorcraft"),("designcraft","selected.designcraft"),("pdfcraft","selected.pdf")):
                open_editor(name)
                peer=status()[1][name][0]
                tabs=wait(lambda:read(name+"/native-tabs").strip(),name+" initial native tab observation")
                require(bool(tabs) and tabs!="-" and tabs!="unsupported",name+" real open native document")
                click("ui_close_document")
                wait(lambda:read("ui-document-close-status") in ("unknown\n","dirty\n"),name+" refuses unsaved fixture")
                require(status()[1][name][0]==peer and read(name+"/native-tabs").strip()==tabs,name+" unsaved document retained")
                edit=ask("m1_edit")
                require(edit[0]=="m1_edited" and edit[-2]=="1",name+" native fixture edit")
                click("ui_close_document");wait(lambda:read("ui-document-close-status")=="dirty\n",name+" dirty document refusal")
                click("ui_close_workspace");wait(lambda:read("ui-close-status")=="dirty\n",name+" dirty workspace refusal")
                require(status()[1][name][0]==peer and ask("state")[-2]=="1",name+" dirty state retained")
                if name=="vectorcraft":
                    bad=base/name/"invalid.vectorcraft";bad.write_bytes(b"invalid synthetic Vector document")
                    original_tabs=read(name+"/native-tabs").strip()
                    require(ask("probe")[0]=="redo","Vector native rendered edit")
                    click("ui_file_save");click("ui_file_cancel")
                    require(read("ui-file-status")=="cancelled\n" and not (base/name/"live-save.vectorcraft").exists(),"Vector picker cancellation")
                    click("ui_file_open");click("ui_file_choice_invalid.vectorcraft");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="dirty\n","Vector dirty reopen refusal")
                    require(ask("probe")[0]=="redo" and read(name+"/native-tabs").strip()==original_tabs and ask("state")[-2]=="1","Vector dirty document retained")
                    click("ui_file_save");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="saved\n","Vector visible native save")
                    target=base/name/"live-save.vectorcraft"
                    payload=target.read_bytes();require(bool(payload),"Vector saved bytes")
                    require(ask("probe")[0]=="redo" and read(name+"/native-tabs").strip()==original_tabs and ask("state")[-2]=="0","Vector save retains original identity and pixels")
                    click("ui_file_save");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="exists\n","Vector no-clobber")
                    require(target.read_bytes()==payload,"Vector collision preserves saved bytes")
                    click("ui_file_open");click("ui_file_choice_invalid.vectorcraft");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="failed\n","Vector invalid decode refused")
                    require(ask("probe")[0]=="redo" and read(name+"/native-tabs").strip()==original_tabs and ask("state")[-2]=="0","Vector invalid decode preserves identity and pixels")
                    click("ui_file_open");click("ui_file_choice_live-save.vectorcraft");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="opened\n","Vector visible native reopen")
                    def reopened_vector():
                        ids=read(name+"/native-tabs").split()
                        return len(ids)==2 and ids[0]==ids[1] and ids[0].isdigit() and " ".join(ids)!=original_tabs
                    wait(reopened_vector,"Vector replacement native identity")
                    require(ask("probe")[0]=="redo" and ask("state")[-2]=="0" and status()[1][name][0]==peer and target.read_bytes()==payload,"Vector native reopened pixels and bytes")
                    print("MOSAIC_M13C_SCOPED_VECTOR_PICKER_PASS",flush=True)
                else:
                    design=name=="designcraft"
                    suffix="designcraft" if design else "pdf"
                    selected="live-copy.designcraft" if design else "live-save.pdf"
                    bad=base/name/("invalid."+suffix);bad.write_bytes(b"invalid native payload")
                    original_tabs=read(name+"/native-tabs").strip()
                    require(ask("probe")[0]=="redo",name+" native edited content")
                    click("ui_file_save");click("ui_file_cancel")
                    require(read("ui-file-status")=="cancelled\n" and not (base/name/selected).exists(),name+" cancel")
                    click("ui_file_open");click("ui_file_choice_invalid."+suffix);click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="dirty\n",name+" dirty reopen")
                    require(ask("probe")[0]=="redo" and read(name+"/native-tabs").strip()==original_tabs,name+" original native identity/content")
                    click("ui_file_save");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")==("copied\n" if design else "saved\n"),name+" native copy/save")
                    target=base/name/selected;payload=target.read_bytes();require(bool(payload),name+" saved bytes")
                    require(ask("probe")[0]=="redo" and ask("state")[-2]==("1" if design else "0") and read(name+"/native-tabs").strip()==original_tabs,name+" correct native save acknowledgment")
                    click("ui_file_save");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="exists\n",name+" collision refusal")
                    require(target.read_bytes()==payload,name+" no overwrite")
                    if design:
                        # Preserve prior fixture Save As lifecycle gate. A copy
                        # is NOT a save of the original; only then reopen cleanly.
                        click("ui_close_document");wait(lambda:read("ui-document-close-status")=="dirty\n","Design copy leaves original dirty")
                        click("ui_close_workspace");wait(lambda:read("ui-close-status")=="dirty\n","Design copy cannot authorize close")
                        result=ask("m1_save")
                        require(result[0]=="m1_saved" and result[-2]=="0","Design original fixture save before clean reopen")
                        original=base/name/filename
                        retained.append((original,original.read_bytes()))
                    click("ui_file_open");click("ui_file_choice_invalid."+suffix);click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="failed\n",name+" invalid decode")
                    require(ask("probe")[0]=="redo" and read(name+"/native-tabs").strip()==original_tabs and ask("state")[-2]=="0",name+" invalid decode preserves native content")
                    click("ui_file_open");click("ui_file_choice_"+selected);click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="opened\n",name+" native reopen")
                    def replacement():
                        ids=read(name+"/native-tabs").split()
                        return len(ids)==2 and ids[0]==ids[1] and ids[0].isdigit() and " ".join(ids)!=original_tabs
                    wait(replacement,name+" replacement native identity")
                    require(ask("probe")[0]=="redo" and ask("state")[-2]=="0" and status()[1][name][0]==peer and target.read_bytes()==payload,name+" reopened content and bytes")
                    print("MOSAIC_M13C_SCOPED_DESIGN_COPY_PICKER_PASS" if design else "MOSAIC_M13C_SCOPED_PDF_PICKER_PASS",flush=True)
                click("ui_close_workspace");wait(lambda:read("ui-close-status")=="documents\n",name+" saved but open workspace refusal")
                click("ui_close_document");wait(lambda:read("ui-document-close-status")=="closed\n",name+" saved native close")
                wait(lambda:read(name+"/native-tabs").strip()=="-",name+" authoritative empty native tabs")
                require(status()[1][name][0]==peer and target.read_bytes()==payload,name+" close retains workspace and bytes")
                click("ui_close_document");wait(lambda:read("ui-document-close-status")=="documents\n",name+" empty document refusal")
                click("ui_close_workspace");wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n",name+" clean workspace close")
                require(read(name+"/exit")=="clean\n" and target.read_bytes()==payload,name+" clean peer exit and bytes")
                retained.append((target,payload))
                print("MOSAIC_M13B_INSTALLED_DOCUMENT_CLOSE_PASS",name,flush=True)
            for name,filename in (("filmcraft","selected.fcproj"),("effectcraft","selected.ecproj")):
                open_editor(name)
                peer=status()[1][name][0]
                require(wait(lambda:read(name+"/native-tabs").strip(),name+" native tab capability")=="unsupported",name+" no fabricated document IDs")
                click("ui_close_workspace")
                wait(lambda:read("ui-close-status") in ("dirty\n","unknown\n"),name+" unsaved project refusal")
                require(status()[1][name][0]==peer,name+" unsaved project retained")
                edit=ask("m1_edit");require(edit[0]=="m1_edited" and edit[-2]=="1",name+" native project edit")
                click("ui_close_workspace");wait(lambda:read("ui-close-status")=="dirty\n",name+" dirty project refusal")
                require(status()[1][name][0]==peer and ask("state")[-2]=="1",name+" native dirty project retained")
                if name=="filmcraft":
                    bad=base/name/"invalid.fcproj";bad.write_bytes(b"invalid synthetic Film project")
                    click("ui_file_save");click("ui_file_cancel")
                    require(read("ui-file-status")=="cancelled\n" and not (base/name/"live-save.fcproj").exists(),"Film picker cancellation")
                    click("ui_file_open");click("ui_file_choice_invalid.fcproj");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="dirty\n","Film dirty reopen refusal")
                    require(ask("probe")[0]=="redo" and ask("state")[-2]=="1","Film original dirty marker retained")
                    # First save through the actual visible UI while dirty.
                    click("ui_file_save");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="saved\n","Film visible native save")
                    target=base/name/"live-save.fcproj";payload=target.read_bytes();require(bool(payload),"Film saved bytes")
                    click("ui_file_save");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="exists\n","Film picker collision refused")
                    click("ui_file_open");click("ui_file_choice_invalid.fcproj");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="failed\n","Film invalid native decode refused")
                    require(ask("probe")[0]=="redo" and ask("state")[-2]=="0","Film failed decode retains marker and clean state")
                    click("ui_file_open");click("ui_file_choice_live-save.fcproj");click("ui_file_confirm")
                    wait(lambda:read("ui-file-status")=="opened\n","Film visible native reopen")
                    require(ask("probe")[0]=="redo" and status()[1][name][0]==peer and target.read_bytes()==payload,"Film native reopen retained marker, workspace and bytes")
                    click("ui_close_workspace");wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n","Film native project close")
                    require(read(name+"/exit")=="clean\n" and target.read_bytes()==payload,"Film clean peer exit and bytes")
                    retained.append((target,payload))
                    print("MOSAIC_M13C_SCOPED_FILM_PICKER_PASS",flush=True)
                    print("MOSAIC_M13B_INSTALLED_PROJECT_CLOSE_PASS",name,flush=True)
                    continue
                require(name=="effectcraft","remaining native project picker")
                bad=base/name/"invalid.ecproj";bad.write_bytes(b"invalid synthetic Effects project")
                require(ask("probe")[0]=="redo","Effects native layer state")
                click("ui_file_save");click("ui_file_cancel")
                require(read("ui-file-status")=="cancelled\n" and not (base/name/"live-save.ecproj").exists(),"Effects picker cancellation")
                click("ui_file_open");click("ui_file_choice_invalid.ecproj");click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="dirty\n","Effects dirty reopen refusal")
                require(ask("probe")[0]=="redo" and ask("state")[-2]=="1","Effects dirty layer state retained")
                click("ui_file_save");click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="saved\n","Effects visible native save")
                target=base/name/"live-save.ecproj";payload=target.read_bytes();require(bool(payload),"Effects saved project")
                require(ask("probe")[0]=="redo" and ask("state")[-2]=="0","Effects save preserves layers and acknowledges clean project")
                click("ui_file_save");click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="exists\n","Effects picker collision refused")
                require(target.read_bytes()==payload,"Effects saved bytes preserved")
                click("ui_file_open");click("ui_file_choice_invalid.ecproj");click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="failed\n","Effects invalid decode refused")
                require(ask("probe")[0]=="redo" and ask("state")[-2]=="0","Effects failed decode preserves layers")
                click("ui_file_open");click("ui_file_choice_live-save.ecproj");click("ui_file_confirm")
                wait(lambda:read("ui-file-status")=="opened\n","Effects visible native reopen")
                require(ask("probe")[0]=="redo" and ask("state")[-2]=="0" and status()[1][name][0]==peer and target.read_bytes()==payload,"Effects native reopened layer state and bytes")
                print("MOSAIC_M13C_SCOPED_EFFECTS_PICKER_PASS",flush=True)
                click("ui_close_workspace");wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n",name+" native project close")
                require(read(name+"/exit")=="clean\n" and target.read_bytes()==payload,name+" clean peer exit and saved bytes")
                retained.append((target,payload))
                print("MOSAIC_M13B_INSTALLED_PROJECT_CLOSE_PASS",name,flush=True)
            open_editor("lightcraft")
            require(wait(lambda:read("lightcraft/native-tabs").strip(),"Light native tab capability")=="unsupported","no fabricated catalog document IDs")
            require(ask("m1_edit")[0]=="m1_edited","native catalog develop edit")
            result=ask("m1_save");require(result[0]=="m1_saved" and result[-2]=="0","catalog persist and flush")
            require(ask("m1_open")[0]=="m1_opened","native catalog reopen verifies saved develop settings")
            catalog=base/"lightcraft/catalog"
            require(ask("probe")[0]=="redo","Light native develop settings before UI")
            light_peer=status()[1]["lightcraft"][0]
            click("ui_file_save");click("ui_file_cancel")
            require(read("ui-file-status")=="cancelled\n","Light catalog cancellation")
            click("ui_file_save");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="flushed\n","Light native catalog flush")
            click("ui_file_open");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="opened\n","Light native same-catalog reopen")
            require(ask("probe")[0]=="redo" and ask("state")[-2]=="0" and status()[1]["lightcraft"][0]==light_peer,"Light persisted native exposure and peer")
            print("MOSAIC_M13C_SCOPED_LIGHT_CATALOG_PASS",flush=True)
            click("ui_close_workspace");wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n","native catalog flush and close")
            require(read("lightcraft/exit")=="clean\n","catalog clean peer exit")
            require((catalog/"catalog.snap").is_file() and (catalog/"catalog.snap").stat().st_size>0,"catalog closing snapshot")
            require(not (catalog/"catalog.lock.owner").exists(),"catalog owner note released at peer exit")
            print("MOSAIC_M13B_INSTALLED_CATALOG_CLOSE_PASS lightcraft",flush=True)
            # Exercise an actual second Photo peer loss after acknowledged
            # save. Keep all existing seven-engine close gates above intact.
            open_editor("photocraft")
            crashed=base/read("directory-photocraft").strip()
            require(crashed.name=="photocraft-2","fresh Photo attempt")
            require(ask("edit")[-2:]==["1","1"],"dirty second Photo native document")
            click("ui_file_save");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="saved\n","second native save acknowledgment")
            second_record=read("ui-checkpoint-status").strip()
            require(second_record.startswith("saved ") and second_record!=checkpoint_record,"new recovery checkpoint")
            second_checkpoint=base/second_record.split(" ",1)[1]
            original=crashed/"live-save.pcraft";original_bytes=original.read_bytes()
            require(second_checkpoint.read_bytes()==original_bytes and second_checkpoint.stat().st_ino!=original.stat().st_ino,"new independent checkpoint")
            # Actual existing private loss injection; never report this as a clean exit.
            require(ask("crash")==["lost"],"actual saved Photo peer loss")
            wait(lambda:layout_position("retry") is not None,"crashed Photo retry UI")
            require("photocraft" not in status()[1] and not (crashed/"exit").exists(),"no false clean close")
            require(original.read_bytes()==original_bytes and second_checkpoint.read_bytes()==original_bytes,"crash preserved original and independent recovery copy")
            # Reopen a fresh peer. Recovery does not automatically overwrite or
            # open anything: explicit import/reopen UI still governs documents.
            click("retry")
            wait(lambda:status()[1].get("photocraft",(0,0,0))[2]==1,"fresh Photo peer after loss",seconds=110)
            require(read("directory-photocraft")=="photocraft-3","fresh recovery attempt")
            fresh=base/"photocraft-3"
            require(not (fresh/"live-save.pcraft").exists(),"retry does not overwrite or silently restore")
            # Explicit recovery never replaces the current native document.
            require(read("ui-recovery-status")=="available\n","lost attempt checkpoint offered")
            require(ask("edit")[-2:]==["1","1"],"fresh native fixture edit")
            require(ask("probe")[0]=="redo","fresh native baseline pixels")
            # A recovery fixture needs distinct real content, not an additional
            # shortcut test. Existing original Undo/Redo gates remain elsewhere.
            recolor=ask("recovery_edit")
            require(recolor[0]=="recovery_edited" and recolor[-2:]==["1","1"],"actual native recolor")
            require(ask("probe")[0]=="redo" and ask("state")[-2]=="1","fresh distinct dirty native content")
            # Photo's probe labels mean before/after pixel matches, not which
            # command ran. After recolor, 'redo' is red and 'undo' is saved blue.
            fresh_tabs=read("photocraft-3/native-tabs").strip()
            fresh_xid=status()[1]["photocraft"][0]
            click("ui_recover_photo")
            wait(lambda:read("ui-recovery-status")=="copied\n","explicit saved checkpoint copy")
            recovered=fresh/"recovered.pcraft"
            require(recovered.read_bytes()==original_bytes and second_checkpoint.read_bytes()==original_bytes
                    and recovered.stat().st_ino!=second_checkpoint.stat().st_ino,"independent recovery copy bytes")
            require(ask("probe")[0]=="redo" and ask("state")[-2]=="1" and read("photocraft-3/native-tabs").strip()==fresh_tabs,"copy preserves dirty native document")
            click("ui_recover_photo")
            wait(lambda:read("ui-recovery-status")=="exists\n","recovery copy collision refused")
            require(recovered.read_bytes()==original_bytes,"no overwrite of recovery copy")
            click("ui_file_open");click("ui_file_choice_recovered.pcraft");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="dirty\n","recovered document cannot discard unsaved changes")
            require(ask("probe")[0]=="redo","dirty recovery refusal preserves native pixels")
            click("ui_file_save");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="saved\n","fresh peer save")
            require(ask("probe")[0]=="redo" and ask("state")[-2]=="0","fresh document saved separately")
            fresh_bytes=(fresh/"live-save.pcraft").read_bytes()
            require(fresh_bytes!=original_bytes,"fresh native saved document differs from crash checkpoint")
            click("ui_file_open");click("ui_file_choice_recovered.pcraft");click("ui_file_confirm")
            wait(lambda:read("ui-file-status")=="opened\n","explicit native recovery reopen")
            require(ask("probe")[0]=="undo" and ask("state")[-2]=="0" and status()[1]["photocraft"][0]==fresh_xid,"actual recovered baseline pixels in same new peer")
            require(read("photocraft-3/native-tabs").strip()!=fresh_tabs,"native replacement document identity")
            retained.extend([(recovered,original_bytes),(fresh/"live-save.pcraft",fresh_bytes)])
            print("MOSAIC_M13D_EXPLICIT_PHOTO_RECOVERY_PASS",flush=True)
            click("ui_close_document");wait(lambda:read("ui-document-close-status")=="closed\n","fresh native close")
            click("ui_close_workspace");wait(lambda:status()==("home",{}) and read("ui-close-status")=="closed\n","fresh peer clean close")
            require(read("photocraft-3/exit")=="clean\n","retry peer clean exit")
            retained.extend([(original,original_bytes),(second_checkpoint,original_bytes)])
            print("MOSAIC_M13D_ACKNOWLEDGED_PHOTO_CHECKPOINT_LOSS_PASS",flush=True)
            require(status()==("home",{}) and not read("exit") and not read("ui-exit-admitted"),"fresh empty host before terminal click")
            click("ui_exit_preview",terminal=True)
            require(all(path.read_bytes()==payload for path,payload in retained),"all saved native bytes preserved after host exit")
            print("MOSAIC_M13_INSTALLED_NATIVE_CLOSE_GATE_PASS",flush=True)
            return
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
        if args.m1_only:
            engines=("photocraft","vectorcraft","filmcraft","effectcraft","lightcraft","designcraft","pdfcraft")
            for engine in engines:
                open_editor(engine)
                if engine in ("photocraft","vectorcraft","designcraft","pdfcraft"):
                    def live_tabs():
                        record=read(engine+"/native-tabs").split()
                        return record if len(record)==2 and record[0]==record[1] and record[0].isdigit() else None
                    wait(live_tabs,"original single-document identity "+engine)
                    print("MOSAIC_M24_NATIVE_TAB_PROJECTION_PASS "+engine,flush=True)
                require(ask("m1_edit")[0]=="m1_edited","native edit "+engine)
                # LightCraft is a journaled catalog, not an unsaved-document model.
                expected="m1_order" if engine=="lightcraft" else "m1_dirty"
                if engine=="lightcraft":
                    require(ask("m1_open")[0] in ("m1_order","m1_dirty"),"catalog refused premature open")
                else:
                    require(ask("m1_open")[0]==expected,"dirty native open refused "+engine)
                    require(ask("m1_finish")[0]=="m1_dirty","dirty native close refused "+engine)
                require(ask("m1_save")[0]=="m1_saved","native save "+engine)
                select("home");select(engine)
                require(ask("m1_open")[0]=="m1_opened","selected native reopen "+engine)
                require(ask("m1_finish")[0]=="m1_closed","acknowledged native close "+engine)
                wait(lambda:status()==("home",{}),"closed native editor "+engine)
                require((base/engine/"exit").read_text()=="clean\n","native clean shutdown")
                if engine!="lightcraft":
                    marker="MOSAIC_M2_NATIVE_PUBLICATION_PASS "+engine
                    require(marker in (base/engine/"peer.log").read_text().splitlines(),"actual native publication proof "+engine)
                    print(marker,flush=True)
                if engine=="photocraft":
                    log_lines=(base/engine/"peer.log").read_text().splitlines()
                    for marker in ("MOSAIC_M2_PHOTO_SAVE_ACK_PASS","MOSAIC_M2_PHOTO_FAILED_OPEN_PRESERVED_PASS","MOSAIC_M2_PHOTO_TWO_NATIVE_DOCUMENTS_PASS"):
                        require(marker in log_lines,"missing native Photo transaction proof "+marker)
                        print(marker,flush=True)
                if engine!="photocraft":
                    log_lines=(base/engine/"peer.log").read_text().splitlines()
                    markers=["MOSAIC_M2_NATIVE_OPEN_PRESERVED_PASS "+engine]
                    save_markers={"vectorcraft":"VECTOR","filmcraft":"FILM","effectcraft":"EFFECT","pdfcraft":"PDF"}
                    if engine in save_markers:markers.append("MOSAIC_M2_"+save_markers[engine]+"_SAVE_ACK_PASS")
                    for marker in markers:
                        require(marker in log_lines,"missing native transaction proof "+marker)
                        print(marker,flush=True)
                extra={"filmcraft":"MOSAIC_M24_FILM_SAVE_AS_ROLLBACK_PASS","designcraft":"MOSAIC_M24_DESIGN_SAFE_COPY_PASS"}
                if engine in extra:
                    marker=extra[engine]
                    require(marker in (base/engine/"peer.log").read_text().splitlines(),"missing native safety proof "+marker)
                    print(marker,flush=True)
                print("MOSAIC_M1_NATIVE_DOCUMENT_PASS",engine,flush=True)
            # Real Home buttons exercise explicit project/standalone mode.
            require(read("project-status")=="standalone\n","standalone without project")
            click("project_open")
            wait(lambda:read("project-status")=="project 8 1\n","seven native documents plus shared asset")
            package=base/"portable-project"
            manifest=(package/"project.mosaic").read_text()
            require(manifest.startswith("MOSAIC_PROJECT\t1\n"),"versioned project manifest")
            require(sum(l.startswith("node\t") for l in manifest.splitlines())==8,"project node count")
            for engine,folder,name in (
                ("photocraft","photo","selected.pcraft"),("vectorcraft","vector","selected.vectorcraft"),
                ("filmcraft","film","selected.fcproj"),("effectcraft","effects","selected.ecproj"),
                ("designcraft","design","selected.designcraft"),("pdfcraft","pdf","selected.pdf"),
            ):
                require((package/"documents"/folder/name).read_bytes()==(base/engine/name).read_bytes(),"portable native bytes "+engine)
            require((package/"documents/light/catalog/catalog.snap").read_bytes()==(base/"lightcraft/catalog/catalog.snap").read_bytes(),"portable catalog snapshot")
            require((package/"assets/shared.png").read_bytes()==(base/"photocraft/shared.png").read_bytes(),"native shared asset bytes")
            require(not (base/"must-not-copy").exists(),"missing asset prevented copy")
            # Actual project metadata (IDs from the immutable manifest, never guessed).
            asset=next(l.split("\t")[1] for l in manifest.splitlines() if l.startswith("node\t") and "\tasset-raster\t" in l)
            photo=next(l.split("\t")[1] for l in manifest.splitlines() if l.startswith("node\t") and "\tphoto\t" in l)
            click("asset_shelf");wait(lambda:read("shelf-status")=="shelf All 8 0\n","eight project items")
            click("shelf_assets");wait(lambda:read("shelf-status")=="shelf Assets 1 0\n","shared PNG filter")
            click("shelf_item_"+asset);wait(lambda:read("shelf-status")==f"shelf Assets 1 {asset}\n","inspect native shared asset")
            click("shelf_pin_"+asset);click("shelf_pinned")
            wait(lambda:read("shelf-status")==f"shelf Pinned 1 {asset}\n","pinned shared asset")
            click("shelf_documents");wait(lambda:read("shelf-status")==f"shelf Documents 7 {asset}\n","seven saved native documents")
            click("shelf_item_"+photo);wait(lambda:read("shelf-status")==f"shelf Documents 7 {photo}\n","inspect saved Photo document")
            click("shelf_recent");wait(lambda:read("shelf-status")==f"shelf Recent 2 {photo}\n","recent actual inspections")
            chord("Escape");wait(lambda:read("shelf-status")=="closed\n","close shelf")
            require(d.get_input_focus().focus.id==host.id,"Home owns native keyboard focus before shortcut")
            # Keep the rapid full chord (including modifier release) to exercise
            # event-local modifier matching even if it arrives in one UI frame.
            chord("Control_L","k");wait(lambda:read("shelf-status")=="palette All 8 0\n","Home Ctrl+K command palette")
            require("MOSAIC_M6_CHROME_SHORTCUT_ADMITTED" in (base/"host.log").read_text().splitlines(),"actual shortcut admission")
            click("shelf_search")
            for key in "raster":chord(key)
            wait(lambda:read("shelf-status")=="palette All 1 0\n","actual keyboard search shared asset")
            require(layout_position("shelf_item_"+asset) is not None and layout_position("shelf_item_"+photo) is None,"typed search result identity")
            chord("Escape");wait(lambda:read("shelf-status")=="closed\n","return Home")
            print("MOSAIC_M6_PROJECT_SHELF_PASS",flush=True)
            click("output_center");wait(lambda:read("output-status")=="open Ready 0 0 0\n","saved package output readiness")
            click("output_png_"+asset);wait(lambda:read("output-status")=="open Ready 0 1 0\n","publish actual native asset")
            require((base/"output-1.png").read_bytes()==(package/"assets/shared.png").read_bytes(),"native exported PNG bytes")
            click("checkpoint_create");wait(lambda:read("output-status")=="open Ready 1 1 0\n","first checkpoint")
            click("checkpoint_create");wait(lambda:read("output-status")=="open Ready 2 1 0\n","second checkpoint")
            click("output_portable");wait(lambda:read("output-message")=="Portable project saved","portable project output")
            def compare_package(copy):
                original={str(p.relative_to(package)):p.read_bytes() for p in package.rglob("*") if p.is_file()}
                actual={str(p.relative_to(copy)):p.read_bytes() for p in copy.rglob("*") if p.is_file()}
                require(original==actual,"exact checkpoint payload and manifest equality")
            for folder in ("checkpoint-1","checkpoint-2","output-portable-project"):compare_package(base/folder)
            # Missing current asset blocks new publication/checkpoint, but a
            # previous complete checkpoint can still restore to a new copy.
            original_png=package/"assets/shared.png";held_png=original_png.with_suffix(".held")
            original_png.rename(held_png)
            wait(lambda:read("output-status")=="open MissingOrUnsafe 2 1 0\n","missing current asset blocks output")
            click("checkpoint_create")
            require(not (base/"checkpoint-3").exists(),"missing payload did not create checkpoint")
            click("checkpoint_restore_1");wait(lambda:read("output-status")=="open MissingOrUnsafe 2 1 1\n","restore previous complete checkpoint")
            require(not original_png.exists(),"restore did not overwrite current package")
            held_png.rename(original_png)
            compare_package(base/"restored-checkpoint-1")
            compare_package(base/"checkpoint-1")
            chord("Escape");wait(lambda:read("output-status")=="closed\n","close output center")
            print("MOSAIC_M8_PACKAGE_OUTPUT_CHECKPOINT_PASS",flush=True)
            click("project_standalone")
            wait(lambda:read("project-status")=="standalone\n","return to standalone")
            click("project_open")
            wait(lambda:read("project-status")=="project 8 1\n","reopen saved project manifest")
            print("MOSAIC_M3_PROJECT_HOME_ROUNDTRIP_PASS",flush=True)
            click("asset_shelf");wait(lambda:read("shelf-status")=="shelf All 8 0\n","reopened project shelf")
            click("shelf_pinned");wait(lambda:read("shelf-status")=="shelf Pinned 0 0\n","no cross-session pin leakage")
            chord("Escape");wait(lambda:read("shelf-status")=="closed\n","close reopened shelf")
            require(ask("quit",allow_exit=True)==["quit"],"M1 host quit")
            require(proc.wait(timeout=30)==0 and read("exit")=="clean\n","M1 clean host")
            print("MOSAIC_M1_SEVEN_DOCUMENT_GATE_PASS",flush=True)
            return
        if args.link_only:
            def pixels(path):
                result=subprocess.run(["convert",str(path),"-alpha","off","-depth","8","rgb:-"],check=True,capture_output=True,timeout=20)
                require(len(result.stdout)==64*64*3,"unexpected linked frame dimensions")
                return result.stdout
            def compare_revision(revision):
                source=pixels(base/"linked-assets"/f"revision-{revision}"/"artwork.png")
                target=pixels(base/"filmcraft"/f"program-{revision}.png")
                # Native compositing and color conversion may round channels differently.
                # Check all pixels in the interior, not just a PNG signature or file name.
                errors=[abs(source[(y*64+x)*3+c]-target[(y*64+x)*3+c])
                        for y in range(8,56) for x in range(8,56) for c in range(3)]
                require(sum(errors)/len(errors)<=8 and max(errors)<=20,"Film render does not match Photo artwork")
                return target
            def open_navigator():
                click("link_navigator")
                wait(lambda:read("navigator-status").startswith("open "),"open native navigator")
                require(d.get_input_focus().focus.id==host.id,"navigator owns keyboard focus")
                require(all(d.create_resource_object("window",xid).get_attributes().map_state!=X.IsViewable for xid,_,_ in status()[1].values()),"native editors hidden while navigator owns input")
            def close_navigator():
                chord("Escape")
                wait(lambda:read("navigator-status")=="closed\n","keyboard close navigator")
                time.sleep(.2);topology(status()[0])
            def connection_options():
                open_navigator()
                click("route_photocraft_filmcraft")
                click("connection_row",button=3)
                wait(lambda:read("navigator-status").startswith("open photocraft filmcraft 1 "),"actual right-click options")
            open_editor("filmcraft")
            require(ask("edit")[-2:]==["1","1"],"Film marker")
            require(ask("save_live")[0]=="live_saved","initial native Film save")
            open_editor("photocraft")
            require(ask("edit")[-2:]==["1","1"],"Photo artwork")
            before_keys=int(ask("state")[3])
            click("command_palette")
            wait(lambda:read("shelf-status")=="palette All 0 0\n","native command palette")
            require(d.get_input_focus().focus.id==host.id,"palette owns focus")
            require(layout_position("command_link_artwork") is not None and layout_position("command_shelf") is None,"context-aware native link command only")
            click("shelf_search")
            for key in "navigator":chord(key)
            wait(lambda:layout_position("command_links") is not None and layout_position("command_link_artwork") is None,"filtered command")
            chord("Return")
            wait(lambda:read("shelf-status")=="closed\n" and read("navigator-status").startswith("open "),"Enter executes single typed command")
            close_navigator()
            require(int(ask("state")[3])==before_keys,"palette keyboard did not leak to Photo")
            print("MOSAIC_M6_COMMAND_PALETTE_PASS",flush=True)
            open_navigator()
            require(read("navigator-status")=="open photocraft filmcraft 0 Available\n","compatible destination suggestion")
            chord("Right");wait(lambda:read("navigator-status")=="open photocraft effectcraft 0 Not supported yet\n","keyboard route selection")
            require(layout_position("navigator_connect") is None and not (base/"linked-assets").exists(),"unsupported route has no link action")
            close_navigator()
            require(int(ask("state")[3])==before_keys,"navigator keys did not leak into original editor")
            open_navigator()
            click("route_photocraft_filmcraft")
            click("navigator_connect")
            wait(lambda:read("navigator-status")=="closed\n","link action returns to original editor")
            wait(lambda:read("link-state")=="pending 1\n","first native navigator publish",seconds=90)
            print("MOSAIC_M5_NAVIGATOR_ROUTE_FOCUS_PASS",flush=True)
            select("filmcraft");wait(lambda:read("link-state")=="current 1\n","automatic initial Film import",seconds=90)
            first=compare_revision(1)
            require(ask("state")[-2:]==["0","1"],"clean native Film after initial import")
            select("photocraft");click("link_toggle")
            wait(lambda:read("link-policy")=="0 0\n","global pause")
            connection_options()
            click("link_pause")
            wait(lambda:read("link-policy")=="0 1\n","individual pause")
            close_navigator()
            require(ask("link_edit")[0]=="link_edited","second original Photo edit")
            click("publish_artwork")
            wait(lambda:read("link-state")=="pending 2\n","second native chrome publish",seconds=90)
            select("filmcraft");time.sleep(.4)
            require(read("link-state")=="pending 2\n" and not (base/"filmcraft/linked-2.fcproj").exists(),"global pause retained destination")
            click("output_center");wait(lambda:read("output-status").startswith("open ") and not read("output-status").startswith("open Ready"),"stale link blocks saved Film output")
            click("output_film_frame")
            require(not (base/"output-1.png").exists(),"stale Film frame not published")
            chord("Escape");wait(lambda:read("output-status")=="closed\n","return from blocked output center")
            topology("filmcraft")
            click("link_toggle");wait(lambda:read("link-policy")=="1 1\n","global resume")
            time.sleep(.4)
            require(read("link-state")=="pending 2\n" and not (base/"filmcraft/linked-2.fcproj").exists(),"individual pause retained destination")
            png=base/"linked-assets/revision-2/artwork.png";held=png.with_suffix(".held")
            png.rename(held);connection_options();click("link_pause")
            wait(lambda:read("link-policy")=="1 0\n","individual resume")
            close_navigator()
            wait(lambda:read("link-state")=="missing\n","missing source blocked refresh")
            open_navigator();click("route_photocraft_filmcraft")
            wait(lambda:read("navigator-status")=="open photocraft filmcraft 0 Missing source\n","visible missing source status")
            close_navigator()
            require(not (base/"filmcraft/linked-2.fcproj").exists(),"missing source never applied")
            # Both original child windows must be mapped in the same root with
            # disjoint geometry and a single native keyboard owner.
            def split_geometry(axis,active):
                name,peers=status()
                require(name==active and set(peers)=={"filmcraft","photocraft"},"split native identities")
                require([w.id for w in root.query_tree().children if w.get_attributes().map_state==X.IsViewable]==[host.id],"one native top-level window")
                rects=[]
                for engine in ("filmcraft","photocraft"):
                    xid,slot,ready=peers[engine]
                    child=d.create_resource_object("window",xid);parent=d.create_resource_object("window",slot)
                    require(ready and child.get_attributes().map_state==X.IsViewable and parent.get_attributes().map_state==X.IsViewable,"both native editors visible")
                    require(child.query_tree().parent.id==slot and parent.query_tree().parent.id==host.id,"split retains native parenting")
                    g=parent.get_geometry();c=child.get_geometry()
                    require(c.x==0 and c.y==0 and c.width==g.width and c.height==g.height,"native child matches allocated pane")
                    rects.append((g.x,g.y,g.width,g.height))
                a,b=rects
                if axis=="horizontal":
                    require(a[0]+a[2]<b[0] and a[1]==b[1] and a[3]==b[3],"disjoint side-by-side native panes")
                else:
                    require(a[1]+a[3]<b[1] and a[0]==b[0] and a[2]==b[2],"disjoint stacked native panes")
                require(d.get_input_focus().focus.id==peers[active][0],"single native keyboard focus")
                return rects
            click("split_with_photocraft")
            wait(lambda:read("split-status")=="horizontal filmcraft photocraft 50 filmcraft\n","native split admitted")
            first_rects=split_geometry("horizontal","filmcraft")
            # Exercise a real drag on the host-owned gap. Synchronize on the
            # actual mouse-down frame and resulting share, not on a guessed sleep.
            x,y=wait(lambda:layout_position("split_divider"),"split divider")
            g=host.get_geometry()
            before=wait(chrome_frame,"divider input frame")
            xtest.fake_input(d,X.MotionNotify,x=g.x+x,y=g.y+y);d.sync()
            wait(lambda:(f:=chrome_frame()) and f[0]>before[0] and abs(f[1]-x)<=1 and abs(f[2]-y)<=1,"divider hover")
            xtest.fake_input(d,X.ButtonPress,1);d.sync()
            try:
                wait(lambda:(f:=chrome_frame()) and f[3]==1,"divider press")
                xtest.fake_input(d,X.MotionNotify,x=g.x+x+110,y=g.y+y);d.sync()
                wait(lambda:read("split-status").startswith("horizontal filmcraft photocraft ") and read("split-status").split()[3]!="50","divider drag changed split")
            finally:
                xtest.fake_input(d,X.ButtonRelease,1);d.sync()
            wait(lambda:(f:=chrome_frame()) and f[3]==0,"divider release")
            resized=split_geometry("horizontal","filmcraft")
            require(resized[0][2]>first_rects[0][2] and resized[1][2]<first_rects[1][2],"actual child windows resized")
            # Switch focus with pane headers, exercise actual pointer and key
            # delivery, and check the other native peer did not receive the key.
            film_keys=int(ask("state")[3])
            click("split_second");wait(lambda:read("split-status").endswith(" photocraft\n"),"focus Photo pane")
            split_geometry("horizontal","photocraft")
            photo_state=ask("state")
            xid,slot,_=status()[1]["photocraft"];g=host.get_geometry();p=d.create_resource_object("window",slot).get_geometry()
            xtest.fake_input(d,X.MotionNotify,x=g.x+p.x+p.width//2,y=g.y+p.y+p.height//2);d.sync()
            wait(lambda:int(ask("state")[2])>int(photo_state[2]),"native split pointer delivered")
            chord("Escape");wait(lambda:int(ask("state")[3])>int(photo_state[3]),"native split keyboard delivered")
            click("split_first");wait(lambda:read("split-status").endswith(" filmcraft\n"),"focus Film pane")
            require(int(ask("state")[3])==film_keys,"inactive Film did not receive Photo key")
            click("split_vertical");wait(lambda:read("split-status").startswith("vertical "),"stacked split")
            split_geometry("vertical","filmcraft")
            click("split_horizontal");wait(lambda:read("split-status").startswith("horizontal "),"side-by-side restored")
            split_geometry("horizontal","filmcraft")
            print("MOSAIC_M7_NATIVE_SPLIT_GEOMETRY_FOCUS_PASS",flush=True)
            held.rename(png)
            wait(lambda:read("link-state")=="current 2\n","automatic native Film relink in split",seconds=90)
            split_geometry("horizontal","filmcraft")
            require(ask("state")[-2:]==["0","1"],"native split destination acknowledged clean")
            click("split_close");wait(lambda:read("split-status")=="single\n","return to single workspace")
            topology("filmcraft")
            print("MOSAIC_M7_SPLIT_LINK_AND_RETURN_PASS",flush=True)
            print("MOSAIC_M4_PAUSE_MISSING_RECOVERY_PASS",flush=True)
            second=compare_revision(2)
            require(sum(abs(a-b) for a,b in zip(first,second))/len(first)>20,"linked rendered artwork did not change")
            click("output_center");wait(lambda:read("output-status")=="open Ready 0 0 0\n","committed Film frame ready")
            click("output_film_frame");wait(lambda:read("output-status")=="open Ready 0 1 0\n","publish actual Film preview")
            require((base/"output-1.png").read_bytes()==(base/"filmcraft/program-2.png").read_bytes(),"committed Film frame bytes")
            require(pixels(base/"output-1.png")==second,"native published frame pixels")
            chord("Escape");wait(lambda:read("output-status")=="closed\n","return to native Film")
            topology("filmcraft")
            print("MOSAIC_M8_LINKED_OUTPUT_READINESS_PASS",flush=True)
            require(ask("link_reopen")[0]=="link_reopened","reopen actual linked Film file")
            require(pixels(base/"filmcraft/program-reopened.png")==second,"linked timeline render differs after reopen")
            require((base/"project-1.mosaic").is_file() and (base/"project-2.mosaic").is_file(),"missing committed project checkpoints")
            require(ask("state")[-2:]==["0","1"],"Film preserved edits and clean state")
            connection_options()
            wait(lambda:read("navigator-status")=="open photocraft filmcraft 1 Up to date\n","native current connection status")
            click("link_snapshot");wait(lambda:read("link-state")=="snapshot\n","freeze last committed revision")
            wait(lambda:read("navigator-status")=="open photocraft filmcraft 0 Snapshot\n","snapshot status")
            click("connection_row",button=3)
            click("link_independent");wait(lambda:read("link-state")=="independent\n","unlink without deleting native assets")
            wait(lambda:read("navigator-status")=="open photocraft filmcraft 0 Independent\n","independent status")
            close_navigator()
            print("MOSAIC_M5_CONTEXT_STATUS_PASS",flush=True)
            require((base/"filmcraft/linked-2.fcproj").is_file() and (base/"linked-assets/revision-2/artwork.png").is_file(),"retained independent content")
            print("MOSAIC_M4_SNAPSHOT_INDEPENDENT_PASS",flush=True)
            finish("filmcraft");select("photocraft");finish("photocraft")
            wait(lambda:status()==("home",{}),"linked workspaces closed")
            require(ask("quit",allow_exit=True)==["quit"],"linked project host quit")
            require(proc.wait(timeout=30)==0 and read("exit")=="clean\n","linked project host clean exit")
            print("MOSAIC_PHOTO_FILM_NATIVE_LIVE_LINK_PASS",flush=True)
            return
        if args.live_files_only:
            for editor in ("filmcraft","photocraft"):
                open_editor(editor)
                require(ask("edit")[-2:]==["1","1"],"dirty "+editor)
                require(ask("close")[0]=="refused","dirty close must refuse")
                reply=ask("save_live")
                require(reply[0]=="live_saved" and reply[-2:]==["0","1"],"save must leave authoritative native session clean")
                require(ask("probe")[0]=="redo","content after save")
                select("home");select(editor)
                require(ask("state")[-2:]==["0","1"],"clean state after tab switch")
                reply=ask("reopen_live")
                require(reply[0]=="live_reopened" and reply[-2:]==["0","1"],"reopen must leave native session clean")
                require(ask("probe")[0]=="redo","native content after reopen")
                finish(editor)
                wait(lambda:status()==("home",{}),"closed "+editor)
            require(ask("quit",allow_exit=True)==["quit"],"live files quit")
            require(proc.wait(timeout=30)==0 and read("exit")=="clean\n","live files clean exit")
            require((base/"session.manifest").is_file(),"saved snapshot absent")
            print("MOSAIC_R13_LIVE_FILE_SERVICE_PASS",flush=True)
            return
        if args.auto_restore:
            expected={"photocraft","filmcraft"}
            wait(lambda:status()[0]=="photocraft" and set(status()[1])==expected and all(v[2] for v in status()[1].values()),"automatic saved workspace restoration",seconds=220)
            time.sleep(.4);topology("photocraft")
            for turn in range(3):
                for editor in ("photocraft","filmcraft"):
                    select(editor)
                    require(set(topology(editor))==expected,"lost restored workspace")
                    require(ask("state")[-2:]==["0","0"],"restored document unexpectedly dirty")
                    require(ask("probe")[0]=="redo","restored native content mismatch")
            finish("filmcraft")
            wait(lambda:status()[0]=="photocraft","return to restored Photo")
            finish("photocraft")
            wait(lambda:status()==("home",{}),"automatic restoration closed")
            require(ask("quit",allow_exit=True)==["quit"],"automatic restoration quit")
            require(proc.wait(timeout=30)==0 and read("exit")=="clean\n","automatic restoration clean exit")
            print("MOSAIC_R13_AUTO_RESTORE_PASS",flush=True)
            return
        if args.lifecycle_only:
            wait(lambda:read("resource-policy")=="0 160 0\n","lazy empty startup")
            require(status()==("home",{}) and not any((base/n).exists() for n in ("photocraft","filmcraft","vectorcraft","effectcraft","lightcraft","designcraft","pdfcraft")),"no eager native engine directories")
            require(not any(pathlib.Path(f"/proc/{proc.pid}/task").glob("*/children")) or not any(f.read_text().strip() for f in pathlib.Path(f"/proc/{proc.pid}/task").glob("*/children")),"no eager native child process")
            print("MOSAIC_M9_LAZY_STARTUP_PASS",flush=True)
            # Verify actual native icon and actual painted welcome tiles, not a mockup.
            from Xlib import Xatom
            palette=(0x4285F4,0xF5AD42,0x9269DC,0xE667AE,0x44B6BC,0xE96464,0x49AE75)
            coords=((22,22),(50,22),(78,22),(22,50),(78,50),(22,78),(78,78))
            def native_icon():
                prop=host.get_full_property(d.intern_atom("_NET_WM_ICON"),Xatom.CARDINAL)
                if prop is None:return None
                data=tuple(int(v) for v in prop.value)
                require(len(data)==10002 and data[:2]==(100,100),"unexpected actual native icon")
                require(all(data[2+y*100+x]==0xFF000000|color for (x,y),color in zip(coords,palette)),"native icon tile pixels")
                return data
            initial_icon=wait(native_icon,"native Mosaic icon")
            wait(lambda:read("brand-status")=="home 1 7\n","full reduced-motion welcome")
            def painted_welcome():
                pos=layout_position("welcome_mark")
                if pos is None:return False
                g=host.get_geometry();x,y=pos
                # Crop actual root pixels. The seven centers are safely inside each tile.
                raw=subprocess.run(["import","-limit","thread","1","-silent","-window","root","-crop",
                    f"76x76+{g.x+x-38}+{g.y+y-38}","+repage","-depth","8","rgb:-"],check=True,capture_output=True,timeout=20).stdout
                require(len(raw)==76*76*3,"actual welcome crop size")
                for (tx,ty),color in zip(coords,palette):
                    offset=(round(ty*.76)*76+round(tx*.76))*3
                    if max(abs(raw[offset+c]-((color>>(16-8*c))&255)) for c in range(3))>5:return False
                return True
            wait(painted_welcome,"actual welcome logo pixels")
            click("about_open");wait(lambda:read("brand-status").startswith("about "),"About opened")
            click("about_license");wait(lambda:read("brand-status").startswith("license "),"Apache license view")
            click("about_notice");wait(lambda:read("brand-status").startswith("notice "),"NOTICE view")
            require(status()==("home",{}),"About must not initialize engines")
            click("about_back");wait(lambda:read("brand-status")=="home 1 7\n","return from About")
            click("reduce_motion");wait(lambda:read("brand-status")=="home 0 7\n","optional animation enabled")
            click("welcome_replay");wait(lambda:read("brand-status")=="home 0 7\n","welcome completes")
            click("reduce_motion");wait(lambda:read("brand-status")=="home 1 7\n","reduced motion restored")
            print("MOSAIC_M12_WELCOME_ICON_LEGAL_PASS",flush=True)
            open_editor("photocraft")
            require(native_icon()==initial_icon,"desktop icon must not change on active workspace")
            require(ask("edit")[-2:]==["1","1"],"dirty Photo fixture")
            brand_photo_xid=status()[1]["photocraft"][0]
            brand_keys=int(ask("state")[3])
            select("home");click("about_open")
            wait(lambda:read("brand-status").startswith("about "),"About with retained dirty native editor")
            require(d.get_input_focus().focus.id==host.id,"About owns focus")
            chord("Escape");wait(lambda:read("brand-status").startswith("home "),"Escape from About")
            select("photocraft")
            require(status()[1]["photocraft"][0]==brand_photo_xid and int(ask("state")[3])==brand_keys and ask("state")[-2:]==["1","1"],"About changed dirty editor or forwarded key")
            print("MOSAIC_M12_ABOUT_NATIVE_STATE_PASS",flush=True)
            open_editor("vectorcraft")
            photo_xid=status()[1]["photocraft"][0]
            def sample(engine):
                return next((line.split() for line in read("resource-sample").splitlines() if line.startswith(engine+" ")),None)
            photo_sample=wait(lambda:sample("photocraft"),"native Photo resource sample")
            require(photo_sample[3].isdigit() and int(photo_sample[3])>0 and photo_sample[4].isdigit(),"actual native RSS and startup time")
            def peer_cadence(engine,ms):
                f=read(engine+"/resource-frame").split()
                return f if len(f)==2 and f[1]==str(ms) else None
            wait(lambda:peer_cadence("photocraft",160),"background cooperative repaint interval")
            click("low_resource");wait(lambda:read("resource-policy")=="1 80 2\n","low resource active policy")
            wait(lambda:peer_cadence("photocraft",250),"low resource background interval")
            require(wait(lambda:peer_cadence("vectorcraft",40),"visible peer stays responsive"),"foreground cadence")
            select("home");wait(lambda:read("resource-policy")=="1 250 2\n","idle host cadence")
            require(wait(lambda:peer_cadence("vectorcraft",250),"hidden vector cadence"),"background cadence")
            select("photocraft")
            require(status()[1]["photocraft"][0]==photo_xid and sample("photocraft")[1]==photo_sample[1],"same retained native session")
            require(ask("state")[-2:]==["1","1"],"dirty state preserved in low-resource mode")
            wait(lambda:peer_cadence("photocraft",40),"foreground cadence restored")
            print("MOSAIC_M9_RESOURCE_POLICY_PASS",flush=True)
            print("MOSAIC_M9_PHOTO_RESOURCE_SAMPLE "+" ".join(photo_sample[1:]),flush=True)
            click("low_resource");wait(lambda:read("resource-policy")=="0 40 2\n","normal resource mode restored")
            select("vectorcraft")
            finish("vectorcraft")
            wait(lambda:status()[0]=="photocraft","return to Photo")
            open_editor("vectorcraft")
            require(read("directory-vectorcraft")=="vectorcraft-2","new attempt directory")
            require(ask("crash")==["lost"],"missing explicit loss acknowledgment")
            wait(lambda:layout_position("retry") is not None,"failed workspace retry")
            require("vectorcraft" not in status()[1],"lost process still registered")
            require(not (base/"vectorcraft-2"/"exit").exists(),"crash falsely acknowledged as clean")
            select("photocraft")
            require(ask("state")[-2:]==["1","1"],"surviving Photo lost native state")
            click("tab_vectorcraft")
            wait(lambda:layout_position("retry") is not None,"explicit retry control")
            click("retry")
            wait(lambda:status()[1].get("vectorcraft",(0,0,0))[2]==1,"retry vector",seconds=110)
            time.sleep(.3);topology("vectorcraft")
            require(read("directory-vectorcraft")=="vectorcraft-3","retry attempt directory")
            finish("vectorcraft")
            wait(lambda:status()[0]=="photocraft","return to Photo")
            print("MOSAIC_R13_REOPEN_AND_LOSS_PASS",flush=True)
            # Open all seven original peers simultaneously. No synthetic substitutes.
            for name in ("vectorcraft","filmcraft","effectcraft","lightcraft","designcraft","pdfcraft"):
                open_editor(name)
                if name=="filmcraft":require(ask("edit")[-2:]==["1","1"],"dirty Film fixture")
                # Each native editor receives real keyboard input while active;
                # Home owns focus without broadcasting to any hidden editor.
                before=int(ask("state")[3])
                select("home")
                require(d.get_input_focus().focus.id==host.id,"Home must own keyboard focus")
                chord("Escape")
                select(name)
                after=int(ask("state")[3])
                require(after==before,"hidden editor received Home keyboard event "+name)
                print("MOSAIC_M24_HOME_INPUT_ISOLATION_PASS "+name,flush=True)
            expected={"photocraft","vectorcraft","filmcraft","effectcraft","lightcraft","designcraft","pdfcraft"}
            for name in sorted(expected):
                select(name)
                require(set(topology(name))==expected,"not all seven workspaces remain live")
                if name in ("photocraft","filmcraft"):require(ask("state")[-2:]==["1","1"],name+" state lost")
            # Observe resident memory only on the isolated Linux fixture processes.
            # This is a point-in-time RSS sum, not unique RAM, peak RAM or GPU use.
            pids=[proc.pid]
            children={int(v) for f in pathlib.Path(f"/proc/{proc.pid}/task").glob("*/children") for v in f.read_text().split()}
            pids.extend(sorted(children))
            rss=[]
            for pid in pids:
                lines=pathlib.Path(f"/proc/{pid}/status").read_text().splitlines()
                value=next(int(line.split()[1]) for line in lines if line.startswith("VmRSS:"))
                rss.append(value)
            require(len(rss)>=8,"expected host plus seven peer process RSS observations")
            print(f"MOSAIC_R13_FIXTURE_RSS_KIB {sum(rss)} processes={len(rss)}",flush=True)
            print("MOSAIC_R13_SEVEN_CONCURRENT_PASS",flush=True)
            for name in ("pdfcraft","designcraft","lightcraft","effectcraft","vectorcraft","filmcraft","photocraft"):
                select(name);finish(name)
            wait(lambda:status()==("home",{}),"all seven closed")
            require(ask("quit",allow_exit=True)==["quit"],"lifecycle host quit")
            require(proc.wait(timeout=30)==0 and read("exit")=="clean\n","lifecycle host clean exit")
            print("MOSAIC_R13_LIFECYCLE_PASS",flush=True)
            return
        if args.restart_only:
            wait(lambda: status()==("home",{}),"empty fresh host")
            topology("home")
            for editor in ("photocraft","filmcraft"):
                open_editor(editor)
            for turn in range(3):
                for editor in ("photocraft","filmcraft"):
                    select(editor)
                    require(set(topology(editor))=={"photocraft","filmcraft"},"missing reopened workspace")
                    require(ask("state")[-2:]==["0","0"],f"{editor} unexpectedly dirty after restart")
                    require(ask("probe")[0]=="redo",f"{editor} saved content after switch {turn+1}")
            finish("filmcraft")
            wait(lambda:status()[0]=="photocraft","return to restored Photo")
            time.sleep(.2);topology("photocraft")
            finish("photocraft")
            wait(lambda:status()==("home",{}),"restored workspaces closed")
            require(ask("quit",allow_exit=True)==["quit"],"restart host quit acknowledgment")
            require(proc.wait(timeout=30)==0 and read("exit")=="clean\n","restart host clean exit")
            print("MOSAIC_R12_FRESH_PROCESS_DOCUMENT_REOPEN_PASS",flush=True)
            return
        open_editor("photocraft");pointer_and_keys("photocraft")
        require(ask("edit")[-2:]==["1","1"],"Photo dirty fixture")
        require(ask("close")[0]=="refused","Photo dirty close")
        # Exercise the original editor shortcut, not a synthetic engine undo call.
        native_edit_chord("photocraft","undo","Control_L","z")
        native_edit_chord("photocraft","redo","Control_L","Shift_L","z")
        print("MOSAIC_R12_PHOTO_NATIVE_UNDO_REDO_PASS",flush=True)
        remaining=("filmcraft",) if args.menu_preflight else ("filmcraft","vectorcraft","effectcraft","lightcraft","designcraft","pdfcraft")
        for name in remaining:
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
                        native_edit_chord(editor,"undo","Control_L","z")
                        native_edit_chord(editor,"redo","Control_L","Shift_L","z")
                        require(ask("state")[-2:]==["1","1"],f"{editor} original content restored")
                        topology(editor)
                print("MOSAIC_R12_PHOTO_FILM_SWITCH_COMMANDS_PASS",flush=True)
                for turn in range(3):
                    for editor in ("photocraft","filmcraft"):
                        select(editor)
                        require(ask("probe")[0]=="redo",f"{editor} pre-click state in cycle {turn+1}")
                        menu_click(editor,"undo")
                        menu_click(editor,"redo")
                        require(ask("state")[-2:]==["1","1"],f"{editor} pointer cycle preserved dirty state")
                print("MOSAIC_R12_PHOTO_FILM_POINTER_MENUS_PASS",flush=True)
            finish(name)
            wait(lambda:status()[0]=="photocraft","return to Photo")
            time.sleep(.2);topology("photocraft")
        require(ask("state")[-2:]==["1","1"],"Photo state across selected editors")
        finish("photocraft")
        wait(lambda:status()[0]=="home" and not status()[1],"all native peers closed")
        require(ask("quit",allow_exit=True)==["quit"],"host quit ack")
        require(proc.wait(timeout=30)==0 and read("exit")=="clean\n","clean root exit")
        if args.menu_preflight:
            print("MOSAIC_MENU_PREFLIGHT_PASS",flush=True)
        else:
            print("MOSAIC_R12_SEVEN_IN_ONE_RUST_SHELL_PASS",flush=True)
    except Exception:
        # Collect bounded evidence before termination destroys the X11 window.
        print(f"--- layout ---\n{read('layout')[-4096:]}--- status ---\n{read('status')[-4096:]}--- shelf ---\n{read('shelf-status')[-256:]}--- chrome input ---\n{read('chrome-input-frame')[-256:]}",flush=True)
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
        # The private fixture host and descendants share a process group.
        # On a failed test, signal the group before tearing down its X11 display.
        # Normal acknowledged shutdown is still required for every passing run.
        if proc.poll() is None:
            try:os.killpg(proc.pid,signal.SIGTERM)
            except ProcessLookupError:pass
            try:proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                try:os.killpg(proc.pid,signal.SIGKILL)
                except ProcessLookupError:pass
                proc.wait(timeout=5)
        # Even if the host has already failed, descendants must not survive cleanup.
        try:os.killpg(proc.pid,signal.SIGKILL)
        except ProcessLookupError:pass
        log.close()
        for path in sorted(base.glob("*/peer.log"))+[base/"host.log"]:
            print(f"--- {path.name} ({path.parent.name}) ---",flush=True)
            print(path.read_text(errors="replace")[-18000:],flush=True)
        d.close()

if __name__=="__main__":main()
