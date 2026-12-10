"""Test the test locator itself without running OCR or launching an editor."""
import subprocess
import unittest
from unittest.mock import patch
from menu_locator import snapshot_words,snapshot_dialog_words

class LocatorTests(unittest.TestCase):
    def test_coordinate_and_resource_bounds(self):
        image=subprocess.CompletedProcess([],0,stdout=b"\x89PNG\r\n\x1a\nfixture")
        tsv=subprocess.CompletedProcess([],0,stdout=b"left\ttop\twidth\theight\tconf\ttext\n40\t80\t24\t16\t99\tEdit\n1\t2\t3\t4\t1\tignored\n")
        with patch("menu_locator.subprocess.run",side_effect=[image,tsv]) as run:
            self.assertEqual(snapshot_words(100,200,120,80,11),[("edit",113,222)])
            self.assertEqual(run.call_count,2)
            for call in run.call_args_list:
                self.assertEqual(call.kwargs["env"]["OMP_THREAD_LIMIT"],"1")
                self.assertTrue(call.kwargs["check"])
                self.assertGreater(call.kwargs["timeout"],8)
    def test_dialog_coordinates_and_bounds(self):
        image=subprocess.CompletedProcess([],0,stdout=b"\x89PNG\r\n\x1a\nfixture")
        tsv=subprocess.CompletedProcess([],0,stdout=b"left\ttop\twidth\theight\tconf\ttext\n40\t80\t24\t16\t99\tproof.pcraft\n")
        with patch("menu_locator.subprocess.run",side_effect=[image,tsv]) as run:
            self.assertEqual(snapshot_dialog_words(100,200,850,550),[("proof.pcraft",126,244)])
            self.assertEqual(run.call_count,2)
            self.assertIn("200%",run.call_args_list[0].args[0])
        with self.assertRaises(ValueError):snapshot_dialog_words(0,0,1201,550)
    def test_timeout_is_never_absence(self):
        with patch("menu_locator.subprocess.run",side_effect=subprocess.TimeoutExpired("import",20)):
            with self.assertRaises(subprocess.TimeoutExpired):
                snapshot_words(0,0,100,80,11)
        image=subprocess.CompletedProcess([],0,stdout=b"\x89PNG\r\n\x1a\nfixture")
        with patch("menu_locator.subprocess.run",side_effect=[image,subprocess.TimeoutExpired("tesseract",35)]):
            with self.assertRaises(subprocess.TimeoutExpired):
                snapshot_words(0,0,100,80,11)
    def test_malformed_output_fails_closed(self):
        image=subprocess.CompletedProcess([],0,stdout=b"\x89PNG\r\n\x1a\nfixture")
        bad=subprocess.CompletedProcess([],0,stdout=b"invalid\n")
        with patch("menu_locator.subprocess.run",side_effect=[image,bad]):
            with self.assertRaises(RuntimeError):
                snapshot_words(0,0,100,80,11)
    def test_invalid_crop(self):
        with self.assertRaises(ValueError):snapshot_words(0,0,651,80,11)

if __name__=="__main__":unittest.main()
