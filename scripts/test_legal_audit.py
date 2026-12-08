"""Offline negative tests for the legal evidence boundary."""
import copy
import json
import unittest
from audit_legal import ROOT, verify, distribution_blockers
class LegalTests(unittest.TestCase):
    def setUp(self):
        self.review=json.loads((ROOT/"docs/legal-review.json").read_text())
        self.pins=json.loads((ROOT/"docs/upstream-pins.json").read_text())["sources"]
        self.blobs=dict(self.review["locked_dependency_blobs"])
        for row in self.review["source_inventory"]:
            prefix="apps/"+row["engine"]
            self.blobs[prefix]=row["source_tree"]
            for path,blob in row["required_notices"].items():self.blobs[prefix+"/"+path]=blob
            for f in row["restricted_brand_files"]:self.blobs[prefix+"/"+f["path"]]=f["blob"]
    def check(self):
        return verify(self.review,self.pins,self.blobs.get)
    def test_current_inventory(self):
        self.assertEqual(len(self.check()),7)
        self.assertEqual(len(distribution_blockers(self.review)),7)
    def test_notice_tamper(self):
        self.blobs["apps/photocraft/NOTICE"]="0"*40
        with self.assertRaises(ValueError):self.check()
    def test_lock_changed(self):
        self.blobs["Cargo.lock"]="0"*40
        with self.assertRaises(ValueError):self.check()
    def test_source_changed(self):
        self.blobs["apps/filmcraft"]="0"*40
        with self.assertRaises(ValueError):self.check()
    def test_cannot_claim_clearance(self):
        self.review["distribution_status"]="cleared"
        with self.assertRaises(ValueError):self.check()
    def test_missing_engine(self):
        self.review["source_inventory"].pop()
        with self.assertRaises(ValueError):self.check()
if __name__=="__main__":
    unittest.main()
