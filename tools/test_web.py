#!/usr/bin/env python3
"""What the browser build's tool is asked for, read from its words: `python tools/test_web.py`."""

import sys
import unittest
from pathlib import Path
from unittest import mock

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

    def test_a_window_is_opened_only_when_asked(self):
        self.assertEqual([web.asked(words).open for words in ([], ["--open"])], [False, True])


class Port(unittest.TestCase):
    def test_a_port_served_already_is_refused(self):
        with web.Server(("127.0.0.1", 0), web.Page) as first, self.assertRaises(OSError):
            web.Server(first.server_address, web.Page)

    def test_a_port_taken_is_said_before_anything_is_built(self):
        with web.Server(("127.0.0.1", 0), web.Page) as first:
            words = ["web.py", "--port", str(first.server_port)]
            with mock.patch.object(sys, "argv", words), mock.patch.object(web, "build") as build:
                self.assertRaises(SystemExit, web.main)
        build.assert_not_called()


if __name__ == "__main__":
    unittest.main()
