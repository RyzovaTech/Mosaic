import json
import os
from pathlib import Path
import tempfile
import unittest
from qa_install import TARGETS,allowed,check,digest,elf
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
if __name__=="__main__":unittest.main()
