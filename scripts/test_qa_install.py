import json
import os
from pathlib import Path
import tempfile
import unittest
from qa_install import TARGETS,allowed,check,digest,elf,admit_restart_photo,admit_restart_native
class PackageTests(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root=Path(self.tmp.name)/"package";self.root.mkdir(mode=0o700)
        self.sha="a"*40
        # pathlib's parents=True applies mode only to the leaf. Mirror
        # the real stager's explicit private intermediate directories.
        (self.root/"bin").mkdir(mode=0o700)
        (self.root/"notices").mkdir(mode=0o700)
        for t in TARGETS[1:]:
            (self.root/"notices"/t).mkdir(mode=0o700)
        for rel in allowed():
            p=self.root/rel;p.parent.mkdir(mode=0o700,parents=True,exist_ok=True)
            if rel.startswith("bin/"):
                # ELF header fixture, never executed or passed to ldd.
                p.write_bytes(b"\x7fELF\x02\x01"+b"\0"*12+b"\x3e\x00"+b"fixture");p.chmod(0o700)
            else:p.write_text("fixture")
        self.manifest=self.root/"manifest.json"
        self.manifest.write_text(json.dumps(dict(schema=1,commit=self.sha,classification="internal-synthetic-qa-only",architecture="linux-x86_64",sha256={rel:digest(self.root/rel) for rel in allowed()})))
    def test_valid_structure(self):
        self.assertEqual(check(self.root,self.sha)["commit"],self.sha)
    def test_non_private_directory_refused(self):
        (self.root/"notices").chmod(0o755)
        with self.assertRaisesRegex(ValueError,"private owned directory required"):
            check(self.root,self.sha)
    def test_wrong_commit(self):
        with self.assertRaises(ValueError):check(self.root,"b"*40)
    def test_changed_binary(self):
        (self.root/"bin/host").write_bytes(b"wrong")
        with self.assertRaises(ValueError):check(self.root,self.sha)
    def test_unexpected_file(self):
        (self.root/"extra").write_text("unexpected")
        with self.assertRaises(ValueError):check(self.root,self.sha)
    def test_symlink_refused(self):
        p=self.root/"bin/host";p.unlink();p.symlink_to(self.root/"bin/photocraft")
        with self.assertRaises(ValueError):check(self.root,self.sha)
    def test_hardlink_refused(self):
        os.link(self.root/"bin/host",self.root/"duplicate")
        with self.assertRaises(ValueError):check(self.root,self.sha)
class DraftRestartTests(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        root=Path(self.tmp.name).resolve()
        self.source=root/"old";self.source.mkdir(mode=0o700)
        self.session=root/"new";self.session.mkdir(mode=0o700)
        self.sha="a"*40
        (self.source/"qa-preview").write_text("internal synthetic preview only\n"+self.sha+"\n")
        self.name="qa-photo-draft-1-3"
        self.folder=self.source/self.name;self.folder.mkdir(mode=0o700)
        self.payload=self.folder/"draft-3.pcraft";self.payload.write_bytes(b"fixture")
        self.receipt=self.folder/"draft.ready"
        self.receipt.write_text("MOSAIC_PHOTO_DRAFT 1 draft-3.pcraft 7\n")
    def admit(self):return admit_restart_photo(self.source,self.session,self.sha,self.name)
    def test_explicit_draft(self):
        self.assertEqual(self.admit(),"photo-draft")
        target=self.session/"qa-photo-draft-restart/recovery.pcraft"
        self.assertEqual(target.read_bytes(),self.payload.read_bytes())
        self.assertNotEqual(target.stat().st_ino,self.payload.stat().st_ino)
        with self.assertRaises(FileExistsError):self.admit()
    def test_no_receipt(self):
        self.receipt.unlink()
        with self.assertRaises(FileNotFoundError):self.admit()
    def test_wrong_kind(self):
        self.receipt.write_text("MOSAIC_PHOTO_CHECKPOINT 1 draft-3.pcraft 7\n")
        with self.assertRaises(ValueError):self.admit()
    def test_wrong_sequence(self):
        self.receipt.write_text("MOSAIC_PHOTO_DRAFT 1 draft-4.pcraft 7\n")
        with self.assertRaises(ValueError):self.admit()
    def test_wrong_length(self):
        self.payload.write_bytes(b"changed length")
        with self.assertRaises(ValueError):self.admit()
    def test_clean_source(self):
        (self.source/"exit").write_text("clean\n")
        with self.assertRaises(ValueError):self.admit()
    def test_wrong_revision(self):
        (self.source/"qa-preview").write_text("internal synthetic preview only\n"+"b"*40+"\n")
        with self.assertRaises(ValueError):self.admit()
    def test_linked_payload(self):
        os.link(self.payload,self.folder/"alias")
        with self.assertRaises(ValueError):self.admit()
class NativeDraftRestartTests(unittest.TestCase):
    def test_all_native_admissions_and_wrong_receipts(self):
        for kind,ext in (("film","fcproj"),("vectorcraft","vectorcraft"),("effectcraft","ecproj"),("designcraft","designcraft"),("pdfcraft","pdf"),("lightcraft","snap")):
            with self.subTest(kind=kind), tempfile.TemporaryDirectory() as tmp:
                root=Path(tmp).resolve();old=root/"old";new=root/"new"
                old.mkdir(mode=0o700);new.mkdir(mode=0o700);sha="a"*40
                (old/"qa-preview").write_text("internal synthetic preview only\n"+sha+"\n")
                ident=f"qa-{kind}-draft-1-3";folder=old/ident;folder.mkdir(mode=0o700)
                leaf="catalog.snap" if kind=="lightcraft" else f"draft-3.{ext}"
                (folder/leaf).write_bytes(b"fixture")
                if kind=="lightcraft":(folder/"catalog.log").write_bytes(b"journal")
                receipt=folder/"draft.ready"
                valid=f"MOSAIC_NATIVE_DRAFT 1 {kind} {leaf} 7"+(" 7" if kind=="lightcraft" else "")+"\n"
                receipt.write_text(valid.replace(" 7"," 8",1))
                with self.assertRaises(ValueError):admit_restart_native(old,new,sha,ident)
                receipt.write_text(valid)
                self.assertEqual(admit_restart_native(old,new,sha,ident),kind+"-draft")
                dest=new/f"qa-{kind}-draft-restart"
                self.assertEqual((dest/("catalog.snap" if kind=="lightcraft" else "recovery."+ext)).read_bytes(),b"fixture")
                if kind=="lightcraft":self.assertEqual((dest/"catalog.log").read_bytes(),b"journal")
                with self.assertRaises(FileExistsError):admit_restart_native(old,new,sha,ident)
if __name__=="__main__":unittest.main()
