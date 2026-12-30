#!/usr/bin/env python3
"""What the browser build's tool is asked for, read from its words: `python tools/test_web.py`."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import web


class Asked(unittest.TestCase):
    def test_nothing_named_builds_then_serves(self):
        self.assertEqual(web.asked([]).what, ["build", "serve"])

    def test_a_flag_alone_still_builds_then_serves(self):
        args = web.asked(["--no-pack", "--port", "9000"])
        self.assertEqual((args.what, args.no_pack, args.port), (["build", "serve"], True, 9000))

    def test_a_step_named_is_the_only_one(self):
        self.assertEqual(web.asked(["serve"]).what, ["serve"])


if __name__ == "__main__":
    unittest.main()
