#!/usr/bin/env python3
"""The flicker tool's reading, on made-up frames (no game, no GPU): `python tools/test_flicker.py`."""

import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent))
import flicker

W, H = 640, 360
S = flicker.Settings(width=160)


def scene(shift=0, light=0):
    """A frame with bands and a lamp; `shift` pans it, `light` brightens it all."""
    im = Image.new("RGB", (W, H), (40 + light, 60 + light, 90 + light))
    draw = ImageDraw.Draw(im)
    for i in range(-200, W + 200, 80):
        x = i + shift
        draw.rectangle([x, 220, x + 40, H], fill=(120 + light, 90 + light, 60 + light))
    draw.ellipse([300 + shift, 60, 360 + shift, 120], fill=(200, 190, 120))
    return im


def lit(im, box, colour=(250, 250, 230)):
    out = im.copy()
    ImageDraw.Draw(out).rectangle([box[0], box[1], box[2] - 1, box[3] - 1], fill=colour)
    return out


def grey(frames):
    return [flicker.shrink(f, S.width) for f in frames]


def hits(frames):
    return flicker.find_hits(grey(frames), S, W // S.width)


class Reading(unittest.TestCase):
    def test_a_still_scene_has_no_blink(self):
        self.assertEqual(hits([scene()] * 10), [])

    def test_a_pan_is_no_blink(self):
        self.assertEqual(hits([scene(shift=6 * i) for i in range(20)]), [])

    def test_exposure_easing_in_is_no_blink(self):
        self.assertEqual(hits([scene(light=2 * i) for i in range(20)]), [])

    def test_one_frame_lamp(self):
        frames = [scene()] * 9
        frames[4] = lit(frames[4], (100, 100, 180, 160))
        found = hits(frames)
        self.assertEqual(len(found), 1)
        h = found[0]
        self.assertEqual((h.index, h.run, h.brighter), (4, 1, True))
        self.assertLessEqual(h.box[0], 100)
        self.assertGreaterEqual(h.box[2], 180)
        self.assertAlmostEqual(h.share, 100 * 80 * 60 / (W * H), delta=1.0)

    def test_a_darker_blink_is_darker(self):
        frames = [scene()] * 7
        frames[3] = lit(frames[3], (420, 240, 520, 330), (5, 5, 5))
        (h,) = hits(frames)
        self.assertFalse(h.brighter)

    def test_a_flash_of_two_frames_is_one_hit(self):
        frames = [scene()] * 9
        frames[3] = lit(frames[3], (100, 100, 180, 160))
        frames[4] = lit(frames[4], (100, 100, 180, 160))
        found = hits(frames)
        self.assertEqual([(h.index, h.run) for h in found], [(3, 2)])

    def test_a_flash_over_the_run_is_a_change(self):
        frames = [scene()] * 3 + [lit(scene(), (100, 100, 180, 160))] * 6 + [scene()] * 3
        self.assertEqual(hits(frames), [])

    def test_a_strip_popping_on_alternate_frames(self):
        frames = [lit(scene(), (500, 20, 520, 200)) if i % 2 else scene() for i in range(12)]
        found = hits(frames)
        self.assertGreaterEqual(len(found), 4)
        self.assertTrue(all(h.run == 1 for h in found))

    def test_the_eye_jumping_and_back_is_the_eyes(self):
        frames = [scene(shift=0)] * 4 + [scene(shift=14)] + [scene(shift=0)] * 4
        (h,) = hits(frames)
        self.assertFalse(h.light)

    def test_a_lamp_while_walking_is_the_lights(self):
        frames = [scene(shift=i) for i in range(9)]
        frames[4] = lit(frames[4], (100, 20, 200, 50))
        (h,) = hits(frames)
        self.assertTrue(h.light)

    def test_a_lamp_is_a_patch_and_a_thin_line_is_an_edge(self):
        frames = [scene()] * 5
        frames[2] = lit(frames[2], (100, 100, 180, 160))
        (lamp,) = hits(frames)
        self.assertGreaterEqual(lamp.solid, flicker.PATCH)
        frames = [scene()] * 5
        frames[2] = scene()
        draw = ImageDraw.Draw(frames[2])
        for x in range(40, 600, 24):
            draw.line([x, 10, x + 60, 200], fill=(250, 250, 230), width=3)
        (edge,) = hits(frames)
        self.assertLess(edge.solid, flicker.PATCH)

    def test_a_blink_under_the_least_share_is_not_one(self):
        frames = [scene()] * 5
        frames[2] = lit(frames[2], (10, 10, 14, 14))
        self.assertEqual(hits(frames), [])

    def test_a_blink_while_panning_is_seen(self):
        frames = [scene(shift=6 * i) for i in range(9)]
        frames[4] = lit(frames[4], (100, 20, 200, 50))
        self.assertEqual(len(hits(frames)), 1)


class Episodes(unittest.TestCase):
    def test_close_hits_are_one_episode_and_far_ones_two(self):
        mk = lambda i, share=1.0: flicker.Hit(i, 1, share, (10, 10, 20, 20), True)  # noqa: E731
        eps, _ = flicker.episodes_of([mk(10), mk(12, 3.0), mk(14), mk(100)], S, start=60.0)
        self.assertEqual(len(eps), 2)
        first = eps[0]
        self.assertEqual((first.frames, first.peak), (3, 3.0))
        self.assertAlmostEqual(first.start, 60 + 10 / 30)
        self.assertAlmostEqual(first.peak_at, 60 + 12 / 30)
        self.assertIn("3 frames", first.kind())
        self.assertEqual(eps[1].kind(), "one frame, brighter")

    def test_against_an_earlier_report(self):
        def ep(blinks, eye=False, patch=True):
            t = blinks[0][0]
            return flicker.Episode(
                t, t, 1, 1.0, t, (0, 0, 1, 1), 1, 0, 1, eye, patch, blinks=blinks
            )

        old = [
            {"start": 10.0, "end": 10.6, "patch": True, "blinks": [[10.0, 1], [10.6, 1]]},
            {"start": 30.0, "end": 30.0, "patch": False, "blinks": [[30.0, 1]]},
        ]
        now = [ep([[10.1, 1]]), ep([[50.0, 1]]), ep([[30.2, 1]], eye=True)]
        got = flicker.compare(now, old)
        self.assertEqual(got["patch"], (1.0, 1.0, ["00:10.5-00:11.0"], ["00:50.0-00:50.5"]))
        self.assertEqual(got["edges"], (0.5, 0.0, ["00:30.0-00:30.5"], []))
        self.assertEqual(got["eye"], (0.0, 0.5, [], ["00:30.0-00:30.5"]))
        self.assertIn("patches: 1.0 s blinking -> 1.0 s", flicker.compared(got)[0])

    def test_a_facing_turning_one_way_and_back_zigzags(self):
        faces = [160.0, 168.0, 173.0, -175.0, 160.0, -175.0]
        records = [{"t": i / 30, "tick": i, "facing": f} for i, f in enumerate(faces)]
        self.assertTrue(flicker.facing_zigzags(records, 0.0, 0.2))
        steady = [{"t": i / 30, "tick": i, "facing": 170.0 + 4 * i} for i in range(6)]
        self.assertFalse(flicker.facing_zigzags(steady, 0.0, 0.2))
        self.assertFalse(flicker.facing_zigzags(records, 5.0, 6.0))

    def test_clock(self):
        self.assertEqual(flicker.clock("1:05.5"), 65.5)
        self.assertEqual(flicker.clock("14"), 14.0)
        self.assertEqual(flicker.shown(65.55), "01:05.5")
        self.assertEqual(flicker.shown(59.96), "01:00.0")
        self.assertEqual(flicker.shown(119.97), "02:00.0")


class Folder(unittest.TestCase):
    def test_frames_on_disk_to_a_report_and_a_close_up(self):
        with tempfile.TemporaryDirectory() as d:
            frames = os.path.join(d, "frames")
            os.makedirs(frames)
            for i in range(12):
                im = lit(scene(), (100, 100, 180, 160)) if i == 6 else scene()
                im.save(os.path.join(frames, f"{i + 1:06}.jpg"), quality=95)
            out = os.path.join(d, "out")
            argv = [
                "flicker.py",
                "--frames",
                frames,
                "--start",
                "0:14",
                "--out",
                out,
                "--width",
                "160",
            ]
            old, sys.argv = sys.argv, argv
            try:
                with open(os.devnull, "w") as quiet:
                    stdout, sys.stdout = sys.stdout, quiet
                    try:
                        code = flicker.main()
                    finally:
                        sys.stdout = stdout
            finally:
                sys.argv = old
            self.assertEqual(code, 1)
            with open(os.path.join(out, "report.json"), encoding="utf-8") as f:
                (ep,) = json.load(f)["episodes"]
            self.assertAlmostEqual(ep["start"], 14 + 6 / 30)
            close = os.path.join(out, "close", os.listdir(os.path.join(out, "close"))[0])
            with Image.open(close) as im:
                self.assertLessEqual(im.size[0], flicker.CLOSE_WIDTH)


if __name__ == "__main__":
    unittest.main()
