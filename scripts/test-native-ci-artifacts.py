#!/usr/bin/env python3
"""Check cache/receipt validation without compiling the original engines."""
import importlib.util
import json
import pathlib
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("native_ci", pathlib.Path(__file__).with_name("native-ci-artifacts.py"))
ci = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ci)

class Verification(unittest.TestCase):
    def test_exact_input_and_payload(self):
        with tempfile.TemporaryDirectory() as directory, patch.object(ci, "source_key", return_value="a"*64):
            p = pathlib.Path(directory)
            payload = p / "binary"
            payload.write_bytes(b"fixture")
            meta = {"target": "host", "source": "a"*64, "environment": "b"*64, "sha256": ci.file_digest(payload)}
            (p / "build.json").write_text(json.dumps(meta))
            self.assertEqual(ci.check_payload(p, "host", "b"*64), meta)
            for target, environment in [("photocraft", "b"*64), ("host", "c"*64)]:
                with self.assertRaises(ValueError):
                    ci.check_payload(p, target, environment)
            with patch.object(ci, "source_key", return_value="d"*64), self.assertRaises(ValueError):
                ci.check_payload(p, "host", "b"*64)
            payload.write_bytes(b"tampered")
            with self.assertRaises(ValueError):
                ci.check_payload(p, "host", "b"*64)

    def test_distinct_tracked_inputs(self):
        keys = [ci.source_key(target) for target in ci.TARGETS]
        self.assertEqual(len(set(keys)), 8)
        self.assertTrue(all(len(key) == 64 for key in keys))

if __name__ == "__main__":
    unittest.main()
