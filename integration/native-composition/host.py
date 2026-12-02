#!/usr/bin/env python3
"""Private Xvfb-only native surface composition candidate; not the product shell."""
import os
import pathlib
import subprocess
import sys
import time
from Xlib import X, display
from Xlib.ext import xtest

def require(condition, message):
    if not condition:
        raise RuntimeError(message)

def publish(path, value):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(value, encoding="utf-8")
    tmp.replace(path)

def wait(predicate, label, peers=(), seconds=60):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        for peer in peers:
            require(peer.process.poll() is None, f"{peer.name} exited early ({peer.process.returncode})")
        result = predicate()
        if result:
            return result
        time.sleep(0.04)
    raise RuntimeError(f"timeout: {label}")

class Peer:
    def __init__(self, name, binary, path, slot):
        self.name, self.path, self.slot = name, path, slot
        self.path.mkdir(mode=0o700)
        profile = path / "profile"
        profile.mkdir(mode=0o700)
        env = dict(os.environ, MOSAIC_PEER_DIR=str(path), HOME=str(profile),
                   XDG_CONFIG_HOME=str(profile / "config"), XDG_DATA_HOME=str(profile / "data"),
                   XDG_CACHE_HOME=str(profile / "cache"), XDG_STATE_HOME=str(profile / "state"),
                   TMPDIR=str(profile / "tmp"), WGPU_BACKEND="vulkan")
        for key in ("XDG_CONFIG_HOME","XDG_DATA_HOME","XDG_CACHE_HOME","XDG_STATE_HOME","TMPDIR"):
            pathlib.Path(env[key]).mkdir(mode=0o700)
        env.pop("WAYLAND_DISPLAY",None)
        self.log = (path / "peer.log").open("w")
        self.process = subprocess.Popen([str(binary),"--private-composition-peer"], env=env,
                                        stdin=subprocess.DEVNULL, stdout=self.log, stderr=subprocess.STDOUT)
        self.seq = 0
        self.window = None

    def attach(self, d, root, width, height):
        record = self.path / "xid"
        wait(record.is_file, f"{self.name} native handle",[self])
        xid = int(record.read_text())
        require(0 < xid <= 0xffffffff, "invalid X11 handle")
        w = d.create_resource_object("window",xid)
        require(w.query_tree().parent.id == root.id, "unexpected original parent")
        require(w.get_attributes().map_state == X.IsUnmapped, "peer was not hidden before attachment")
        w.reparent(self.slot,0,0)
        w.configure(x=0,y=0,width=width,height=height,border_width=0)
        d.sync()
        require(w.query_tree().parent.id == self.slot.id,"native parent mismatch")
        require(w.get_attributes().map_state == X.IsUnmapped,"peer mapped too early")
        self.window = w
        publish(self.path / "attached","yes\n")
        print(f"MOSAIC_PREMAP_ATTACH_PASS {self.name}",flush=True)

    def ask(self, op):
        self.seq += 1
        publish(self.path / "request",f"{self.seq} {op}\n")
        def reply():
            p=self.path/"reply"
            if not p.is_file():
                return None
            v=p.read_text().split()
            if len(v)==6 and int(v[0])==self.seq:
                return v
            return None
        v=wait(reply,f"{self.name} {op}",[] if op=="save_close" else [self])
        return dict(status=v[1],frames=int(v[2]),pointer=int(v[3]),dirty=int(v[4]),edited=int(v[5]))

    def finish(self):
        require(self.process.wait(timeout=30)==0,f"{self.name} nonzero exit")
        require((self.path/"exit").read_text()=="clean\n",f"{self.name} lacks native exit ack")
        self.log.close()

    def cleanup(self):
        if self.process.poll() is None:
            self.process.terminate()
            try: self.process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait(timeout=5)
        if not self.log.closed: self.log.close()

def main():
    require(len(sys.argv)==4,"usage: host.py PHOTO_BINARY FILM_BINARY PRIVATE_DIR")
    require(os.environ.get("MOSAIC_PRIVATE_XVFB")=="1","private display only")
    binaries=[pathlib.Path(p).resolve(strict=True) for p in sys.argv[1:3]]
    base=pathlib.Path(sys.argv[3]).resolve(strict=True)
    d=display.Display()
    require(d.has_extension("XTEST"),"XTEST missing")
    root=d.screen().root
    width,height,header=1280,840,40
    host=root.create_window(10,10,width,height,0,d.screen().root_depth,X.InputOutput,X.CopyFromParent,
                            background_pixel=0x202126,event_mask=X.ExposureMask|X.ButtonPressMask|X.StructureNotifyMask)
    host.set_wm_name("Mosaic native composition research")
    gc=host.create_gc(foreground=0xffffff,background=0x202126)
    slots=[host.create_window(0,header,width,height-header,0,d.screen().root_depth,X.InputOutput,
                              X.CopyFromParent,background_pixel=0x111111) for _ in range(2)]
    host.map()
    d.sync()
    peers=[]
    active=None
    def draw_tabs():
        host.clear_area(0,0,width,header)
        for i,label in enumerate(("Photo","Film")):
            gc.change(foreground=0x465265 if active==i else 0x282a30)
            host.fill_rectangle(gc, i*180+4,4,174,32)
            gc.change(foreground=0xffffff)
            host.draw_text(gc,i*180+18,25,label)
        d.flush()
    def assert_topology():
        require(host.query_tree().parent.id==root.id,"host not top-level")
        visible=[w.id for w in root.query_tree().children if w.get_attributes().map_state==X.IsViewable]
        require(visible==[host.id],f"unexpected visible top-level windows: {visible}")
        for i,p in enumerate(peers):
            if p.process.poll() is not None: continue
            require(p.window.query_tree().parent.id==slots[i].id,"peer escaped native slot")
            expected=X.IsViewable if active==i else X.IsUnviewable
            require(p.window.get_attributes().map_state==expected,"native peer visibility mismatch")
    def select(i):
        nonlocal active
        for j,slot in enumerate(slots):
            if i!=j: slot.unmap()
        slots[i].map()
        peers[i].window.map()
        d.sync()
        peers[i].window.set_input_focus(X.RevertToParent,X.CurrentTime)
        d.sync()
        active=i
        draw_tabs()
        require(d.get_input_focus().focus.id==peers[i].window.id,"native focus mismatch")
        assert_topology()
    def click_tab(i):
        # Real XTEST click in host navigation, not a call to select().
        xtest.fake_input(d,X.MotionNotify,x=10+i*180+50,y=10+20)
        xtest.fake_input(d,X.ButtonPress,1)
        xtest.fake_input(d,X.ButtonRelease,1)
        d.sync()
        def poll():
            while d.pending_events():
                ev=d.next_event()
                if ev.type==X.Expose: draw_tabs()
                if ev.type==X.ButtonPress and ev.window.id==host.id:
                    require(ev.event_y<header,"unexpected host click")
                    chosen=ev.event_x//180
                    require(chosen==i,"wrong native tab")
                    select(chosen)
                    return True
            return False
        wait(poll,f"native tab click {i}")
    try:
        # Start hidden; attach each before permitting its original App to draw.
        for i,name in enumerate(("photocraft","filmcraft")):
            p=Peer(name,binaries[i],base/name,slots[i])
            peers.append(p)
            p.attach(d,root,width,height-header)
            # Make this child viewable long enough for the first original paint.
            slots[i].map()
            p.window.map()
            d.sync()
            wait((p.path/"drawn").is_file,f"{name} original UI drawn",[p])
            slots[i].unmap()
            d.sync()
        select(0)
        first=peers[0].ask("state")
        require(first["frames"]>=1,"no Photo UI frame")
        # Native pointer routing: movement in the live editor surface; no screenshot transport.
        xtest.fake_input(d,X.MotionNotify,x=10+600,y=10+header+300)
        d.sync()
        wait(lambda: peers[0].ask("state")["pointer"]>first["pointer"],"Photo native pointer delivery",peers,seconds=15)
        require(peers[0].ask("edit")["dirty"]==1,"Photo edit not dirty")
        require(peers[0].ask("close")["status"]=="refused","Photo dirty close accepted")
        click_tab(1)
        first=peers[1].ask("state")
        require(first["frames"]>=1,"no Film UI frame")
        xtest.fake_input(d,X.MotionNotify,x=10+720,y=10+header+400)
        d.sync()
        wait(lambda: peers[1].ask("state")["pointer"]>first["pointer"],"Film native pointer delivery",peers,seconds=15)
        require(peers[1].ask("edit")["dirty"]==1,"Film edit not dirty")
        require(peers[1].ask("close")["status"]=="refused","Film dirty close accepted")
        click_tab(0)
        state=peers[0].ask("state")
        require(state["edited"]==1 and state["dirty"]==1,"Photo session lost during Film selection")
        print("MOSAIC_CROSS_FORK_SWITCH_PASS Photo -> Film -> Photo; one native top-level",flush=True)
        # Resize the active native surface, then let both peers acknowledge original fixture state.
        host.configure(width=1120,height=760)
        for p in peers:
            p.slot.configure(width=1120,height=720)
            p.window.configure(width=1120,height=720)
        d.sync()
        require(peers[0].window.get_geometry().width==1120,"Photo resize mismatch")
        require(peers[1].window.get_geometry().height==720,"Film resize mismatch")
        assert_topology()
        require(peers[0].ask("state")["edited"]==1,"Photo state lost after resize")
        click_tab(1)
        require(peers[1].ask("state")["dirty"]==1,"Film session lost during Photo selection")
        # Finish Film first; do not destroy the parent with unsaved children.
        require(peers[1].ask("save_close")["status"]=="saved","Film save failed")
        peers[1].finish()
        slots[1].unmap()
        slots[0].map()
        peers[0].window.map()
        d.sync()
        active=0
        assert_topology()
        require(peers[0].ask("save_close")["status"]=="saved","Photo save failed")
        peers[0].finish()
        print("MOSAIC_NATIVE_COMPOSITION_CANDIDATE_PASS",flush=True)
    finally:
        for p in peers:
            p.cleanup()
            print(f"--- {p.name} native peer log ---",flush=True)
            log=(p.path/"peer.log").read_text(errors="replace")
            print(log[-16000:],flush=True)
        host.destroy()
        d.sync()
        d.close()

if __name__=="__main__":
    main()
