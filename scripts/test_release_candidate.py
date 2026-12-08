"""Offline M10 tests: exact run/job evidence and candidate subtree isolation."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import release_candidate as rc
import prepare_upstream_candidate as prep

class EvidenceTests(unittest.TestCase):
    def setUp(self):
        self.commit = "a"*40
        self.runs = []
        self.jobs = {}
        for index, (path, expected) in enumerate(rc.WORKFLOWS.items(), 1):
            self.runs.append(dict(id=index,path=path,head_sha=self.commit,head_repository={"full_name":rc.REPO},
                                  event="push",status="completed",conclusion="success"))
            self.jobs[index] = [dict(name=name,status="completed",conclusion="success",head_sha=self.commit,
                                     steps=[dict(name=s,conclusion="success") for s in steps])
                                for name,steps in expected.items()]
    def fetch(self,path):
        if "/jobs?" in path:
            jobs=self.jobs[int(path.split("/runs/")[1].split("/")[0])]
            return {"total_count":len(jobs),"jobs":jobs}
        return {"total_count":len(self.runs),"workflow_runs":self.runs}
    def test_exact_evidence(self):
        self.assertEqual(len(rc.ci_evidence(self.commit,self.fetch)),3)
        with self.assertRaises(ValueError):rc.ci_evidence("b"*40,self.fetch)
    def test_skipped_gate_fails(self):
        self.jobs[3][-1]["steps"][1]["conclusion"]="skipped"
        with self.assertRaises(ValueError):rc.ci_evidence(self.commit,self.fetch)
    def test_newer_failed_run_blocks(self):
        self.runs.append(dict(self.runs[-1],id=99,conclusion="failure"))
        with self.assertRaises(ValueError):rc.ci_evidence(self.commit,self.fetch)
    def test_missing_build_fails(self):
        self.jobs[3].pop(0)
        with self.assertRaises(ValueError):rc.ci_evidence(self.commit,self.fetch)
    def test_fork_run_not_accepted(self):
        self.runs[-1]["head_repository"]={"full_name":"other/Mosaic"}
        with self.assertRaises(ValueError):rc.ci_evidence(self.commit,self.fetch)
    def test_upstream_inventory_unknown(self):
        pins=[dict(name="photocraft",commit="a"*40,tree="b"*40)]
        rows=rc.upstream_inventory(pins,lambda _:{"sha":"c"*40,"commit":{"tree":{"sha":"d"*40}}})
        self.assertEqual(rows[0]["state"],"changed")
        self.assertEqual(rc.upstream_inventory(pins,lambda _: {})[0]["state"],"unknown")
    def test_receipt_no_overwrite(self):
        with tempfile.TemporaryDirectory() as tmp:
            path=Path(tmp)/"receipt"
            rc.write_new(path,{"test":1})
            with self.assertRaises(FileExistsError):rc.write_new(path,{"test":2})
            self.assertEqual(json.loads(path.read_text()),{"test":1})

class TreeTests(unittest.TestCase):
    def test_temporary_index_preserves_checkout_and_other_tree(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            def g(*args):
                return subprocess.check_output(["git",*args],cwd=root,text=True).strip()
            g("init","-q");g("config","user.name","Fixture");g("config","user.email","fixture@example.invalid")
            (root/"apps/photocraft").mkdir(parents=True);(root/"apps/filmcraft").mkdir(parents=True)
            (root/"docs").mkdir()
            (root/"apps/photocraft/a").write_text("old")
            (root/"apps/filmcraft/b").write_text("retain")
            (root/"docs/upstream-pins.json").write_text("{}")
            g("add",".");g("commit","-qm","base")
            base=g("rev-parse","HEAD")
            old=g("rev-parse","HEAD:apps/photocraft")
            other=g("rev-parse","HEAD:apps/filmcraft")
            (root/"apps/photocraft/a").write_text("new")
            (root/"apps/photocraft/c").write_bytes(b"\x00\xff")
            g("add",".");g("commit","-qm","new source fixture")
            new=g("rev-parse","HEAD");tree=g("rev-parse","HEAD:apps/photocraft")
            g("checkout","--detach",base)
            pin={"name":"photocraft","path":"apps/photocraft","commit":"a"*40,"tree":old}
            pins=[pin,{"name":"filmcraft","path":"apps/filmcraft","commit":"b"*40,"tree":other}]
            with patch.object(prep,"ROOT",root):
                result=prep.prepare_tree(base,pin,pins,new,tree)
            self.assertEqual(g("rev-parse",result+":apps/photocraft"),tree)
            self.assertEqual(g("rev-parse",result+":apps/filmcraft"),other)
            self.assertEqual(g("rev-parse","HEAD"),base)
            self.assertEqual(g("status","--porcelain"),"")
            self.assertEqual((root/"apps/photocraft/a").read_text(),"old")
            self.assertEqual(json.loads(g("show",result+":docs/upstream-pins.json"))["sources"][0]["commit"],new)
if __name__=="__main__":
    unittest.main()
