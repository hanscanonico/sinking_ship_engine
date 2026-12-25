#!/usr/bin/env python3
"""The looks tool's comparison, on made-up shots (no game, no GPU): `python tools/test_looks.py`."""

import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent))
import looks

W, H = 1600, 900


def scene():
    """A shot-sized picture with something in it: bands of colour and a few shapes."""
    im = Image.new("RGB", (W, H), (40, 60, 90))
    draw = ImageDraw.Draw(im)
    for i in range(0, W, 100):
        draw.rectangle([i, 600, i + 60, H], fill=(30 + i % 200, 80, 120))
    draw.ellipse([300, 100, 700, 400], fill=(200, 180, 90))
    return im


def changed(im, box, colour=(250, 20, 20)):
    out = im.copy()
    ImageDraw.Draw(out).rectangle([box[0], box[1], box[2] - 1, box[3] - 1], fill=colour)
    return out


class Diff(unittest.TestCase):
    def test_identical_is_no_change(self):
        a = scene()
        d = looks.diff_images(a, a.copy(), 24)
        self.assertEqual((d.off, d.box, d.regions, d.max_delta), (0, None, 0, 0))
        self.assertFalse(d.scattered)

    def test_one_rectangle(self):
        a = scene()
        d = looks.diff_images(changed(a, (812, 402, 830, 413)), a, 24)
        self.assertEqual(d.box, (812, 402, 830, 413))
        self.assertEqual(d.off, 18 * 11)
        self.assertEqual(d.regions, 1)
        self.assertFalse(d.scattered)
        self.assertEqual(d.focus, d.box)
        self.assertEqual(d.max_delta, 250 - 40)
        self.assertEqual(looks.shown_box(d.box), "812,402-829,412 (18x11)")

    def test_under_tolerance_is_no_change(self):
        a = scene()
        d = looks.diff_images(changed(a, (10, 10, 50, 50), (60, 60, 90)), a, 24)
        self.assertEqual((d.off, d.box), (0, None))
        self.assertEqual(d.max_delta, 20)

    def test_two_rectangles_two_regions(self):
        a = scene()
        b = changed(changed(a, (100, 100, 110, 110)), (300, 120, 305, 125))
        d = looks.diff_images(b, a, 24)
        self.assertEqual(d.regions, 2)
        self.assertEqual(d.box, (100, 100, 305, 125))
        self.assertFalse(d.scattered)

    def test_scattered_crops_the_densest_part(self):
        a = scene()
        b = a.copy()
        for x, y in [(20, 20), (1500, 40), (60, 820), (1540, 860), (800, 450)]:
            b = changed(b, (x, y, x + 2, y + 2))
        b = changed(b, (1200, 500, 1240, 530))  # the densest part
        d = looks.diff_images(b, a, 24)
        self.assertTrue(d.scattered)
        self.assertEqual(d.regions, 6)
        self.assertEqual(d.box, (20, 20, 1542, 862))
        self.assertEqual(d.focus, (1200, 500, 1240, 530))

    def test_other_size_is_none(self):
        self.assertIsNone(looks.diff_images(scene(), scene().resize((800, 450)), 24))


class CloseUp(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def write(self, now, before):
        d = looks.diff_images(now, before, 24)
        path = os.path.join(self.dir.name, "close.png")
        size = looks.close_up(now, before, d, path, 24)
        self.assertTrue(os.path.exists(path))
        with Image.open(path) as im:
            self.assertEqual(im.size, size)
        return size

    def test_tiny_change_is_scaled_up(self):
        a = scene()
        w, h = self.write(changed(a, (812, 402, 815, 405)), a)
        # 3 px padded by 12 on each side is 27 px; scaled up whole times, at most 8.
        self.assertEqual((w, h), (3 * 27 * 8 + 2 * looks.GAP, looks.LABEL + 27 * 8))

    def test_whole_frame_change_is_capped(self):
        a = scene()
        w, h = self.write(changed(a, (0, 0, W, H)), a)
        self.assertLessEqual(w, looks.CLOSE_WIDTH)
        self.assertLessEqual(h, looks.CLOSE_HEIGHT)
        self.assertGreater(w, looks.CLOSE_WIDTH - 10)

    def test_tall_change_is_capped_by_height(self):
        a = scene()
        w, h = self.write(changed(a, (700, 0, 720, H)), a)
        self.assertLessEqual(w, looks.CLOSE_WIDTH)
        self.assertLessEqual(h, looks.CLOSE_HEIGHT)


class CheckShot(unittest.TestCase):
    """A shot and its baseline on disk, as looks-out/now and looks/baseline hold them."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.out = os.path.join(self.dir.name, "looks-out")
        self.before = os.path.join(self.dir.name, "before.png")
        self.now = os.path.join(self.dir.name, "now.png")
        scene().save(self.before)

    def check(self, now):
        now.save(self.now)
        return looks.check_shot("deck", self.now, self.before, self.out, 24, 0.0, "kept")

    def test_same(self):
        c = self.check(scene())
        self.assertFalse(c.changed)
        self.assertIsNone(c.detail)
        self.assertEqual(c.say, "deck: kept, 0.00% changed (0 px), mean 0.00 ")
        self.assertTrue(os.path.exists(os.path.join(self.out, "diff", "deck.png")))
        self.assertFalse(os.path.exists(os.path.join(self.out, "close", "deck.png")))

    def test_changed(self):
        c = self.check(changed(scene(), (812, 402, 830, 413)))
        self.assertTrue(c.changed)
        self.assertEqual(c.say, "deck: kept, 0.01% changed (198 px), mean 0.01 CHANGED")
        close = os.path.join(self.out, "close", "deck.png")
        self.assertTrue(os.path.exists(close))
        with Image.open(close) as im:
            self.assertLessEqual(im.size[0], looks.CLOSE_WIDTH)
        self.assertEqual(
            c.detail,
            "  deck: 198 px over 24 in 1 region, box 812,402-829,412 (18x11), "
            f"max delta 210 -> {looks.where(close)}",
        )

    def test_changed_then_same_drops_the_close_up(self):
        self.check(changed(scene(), (10, 10, 20, 20)))
        close = os.path.join(self.out, "close", "deck.png")
        self.assertTrue(os.path.exists(close))
        self.check(scene())
        self.assertFalse(os.path.exists(close))

    def test_where(self):
        self.assertEqual(
            looks.where(os.path.join(looks.ROOT, "looks-out", "close", "a.png")),
            "looks-out/close/a.png",
        )
        self.assertNotIn("\\", looks.where(self.now))

    def test_other_size(self):
        c = self.check(scene().resize((800, 450)))
        self.assertTrue(c.changed)
        self.assertIsNone(c.say)
        self.assertEqual(c.detail, "  deck: another size, 800x450 against the baseline's 1600x900")


class Take(unittest.TestCase):
    """A shot taken: the game started, again while another GPU process holds the lock."""

    def take(self, codes):
        """`take` with a game ending on each of `codes` in turn, writing its shot when on 0."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        runs = []

        def run(command, **_):
            runs.append(command)
            code = codes[len(runs) - 1]
            if code == 0:
                scene().save(command[command.index("--shot") + 1])
            return mock.Mock(returncode=code, stdout="", stderr="another holds the GPU")

        with (
            mock.patch.object(looks.subprocess, "run", run),
            mock.patch.object(looks.time, "sleep", lambda _: None),
        ):
            path, said = looks.take("game", "deck", ["--ship", "tug"], tmp.name)
        return path, said, len(runs)

    def test_waits_while_another_holds_the_gpu(self):
        path, said, runs = self.take([looks.GPU_HELD, looks.GPU_HELD, 0])
        self.assertEqual(runs, 3)
        self.assertTrue(path.endswith("deck.png"))
        self.assertTrue(said.endswith(" s"), said)

    def test_a_failure_is_not_tried_again(self):
        path, said, runs = self.take([1, 0])
        self.assertEqual(runs, 1)
        self.assertIsNone(path)
        self.assertTrue(said.startswith("failed (1)"), said)

    def test_gives_up_once_it_has_waited_long_enough(self):
        with mock.patch.object(looks, "GPU_WAIT", -1):
            path, said, runs = self.take([looks.GPU_HELD, 0])
        self.assertEqual(runs, 1)
        self.assertIsNone(path)
        self.assertTrue(said.startswith(f"failed ({looks.GPU_HELD})"), said)


class Together(unittest.TestCase):
    """One launch for a ship's shots, and what differs taken again alone."""

    SHOTS = (
        ("late", ["--ship", "tug", "--ticks", "900"], ""),
        ("crowd", ["--ship", "tug", "--seats", "128", "--ticks", "9"], ""),
        ("menu", ["--ship", "tug"], ""),
        ("deck", ["--ship", "tug", "--ticks", "200", "--room", "engine room"], ""),
    )

    def looked(self, draws, knows=True, before=None):
        """`looks.py` over SHOTS on a game drawing `draws(name, alone)`; what it said and ran.
        `before(now)` leaves in OUT/now what a run cut off did, and `--go-on` is given."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        base = os.path.join(tmp.name, "baseline")
        if before:
            os.makedirs(os.path.join(tmp.name, "now"))
            before(Path(tmp.name, "now"))
        flags = ["--go-on"] if before else []
        os.makedirs(base)
        for name, _, _ in self.SHOTS:
            scene().save(os.path.join(base, name + ".png"))
        runs = []

        def run(command, **_):
            alone = "--shot" in command
            if alone:
                paths = [command[command.index("--shot") + 1]]
            else:
                listed = Path(command[command.index("--shots") + 1]).read_text(encoding="utf-8")
                rows = [line.split("\t") for line in listed.splitlines()]
                paths = [row[row.index("--shot") + 1] for row in rows]
            runs.append([Path(path).stem for path in paths])
            if not alone and not knows:
                return mock.Mock(returncode=2, stdout="", stderr="--shots is no flag")
            for path in paths:
                draws(Path(path).stem, alone).save(path)
            return mock.Mock(returncode=0, stdout="", stderr="")

        said = io.StringIO()
        with (
            mock.patch.object(looks, "SHOTS", self.SHOTS),
            mock.patch.object(looks, "BASELINE", base),
            mock.patch.object(looks.subprocess, "run", run),
            mock.patch.object(
                sys, "argv", ["looks.py", "--exe", __file__, "--out", tmp.name, *flags]
            ),
            contextlib.redirect_stdout(said),
        ):
            code = looks.main()
        return code, said.getvalue(), runs

    def test_one_launch_her_moments_in_order(self):
        code, said, runs = self.looked(lambda _name, _alone: scene())
        self.assertEqual(code, 0, said)
        self.assertEqual(runs, [["menu", "deck", "late"], ["crowd"]])

    def test_a_changed_shot_is_taken_again_alone(self):
        moved = changed(scene(), (100, 100, 140, 120))
        code, said, runs = self.looked(lambda name, _alone: moved if name == "deck" else scene())
        self.assertEqual(code, 1)
        self.assertIn(["deck"], runs)
        self.assertIn("looks: CHANGED 1 of 4", said)

    def test_a_shot_changed_only_among_others_is_the_same(self):
        moved = changed(scene(), (100, 100, 140, 120))
        code, said, _ = self.looked(
            lambda name, alone: moved if name == "deck" and not alone else scene()
        )
        self.assertEqual(code, 0, said)
        self.assertIn("deck: changed only after", said)

    @staticmethod
    def cut_off(made, taken):
        """What a run cut off leaves: its stamp, shots taken since, an older one, half of one."""

        def leave(now):
            scene().save(now / "menu.png")
            os.utime(now / "menu.png", (1, 1))
            (now / "taken-of.txt").write_text(made + "\n", encoding="utf-8")
            os.utime(now / "taken-of.txt", (2, 2))
            for name in taken:
                scene().save(now / f"{name}.png")
            whole = (now / f"{taken[0]}.png").read_bytes()
            (now / "crowd.png").write_bytes(whole[: len(whole) // 2])

        return leave

    def test_going_on_takes_only_what_is_missing(self):
        left = self.cut_off(looks.made_of(__file__), ["deck", "late"])
        code, said, runs = self.looked(lambda _name, _alone: scene(), before=left)
        self.assertEqual(code, 0, said)
        self.assertEqual(sorted(runs), [["crowd"], ["menu"]], "one older, one half written")
        self.assertIn("2 of 4 kept", said)

    def test_going_on_with_another_game_takes_them_all(self):
        left = self.cut_off("another", ["deck", "late"])
        code, said, runs = self.looked(lambda _name, _alone: scene(), before=left)
        self.assertEqual(code, 0, said)
        self.assertEqual(runs, [["menu", "deck", "late"], ["crowd"]])

    def test_a_game_from_before_takes_them_one_by_one(self):
        code, said, runs = self.looked(lambda _name, _alone: scene(), knows=False)
        self.assertEqual(code, 0, said)
        self.assertEqual(sorted(runs[1:]), [["crowd"], ["deck"], ["late"], ["menu"]])


class CompareOnly(unittest.TestCase):
    """`--compare-only`: the shots kept in OUT/now against the baseline, no game started."""

    def test_report_redone_from_kept_shots(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        out, base = os.path.join(tmp.name, "looks-out"), os.path.join(tmp.name, "baseline")
        os.makedirs(os.path.join(out, "now"))
        os.makedirs(base)
        for name in ("one", "two"):
            scene().save(os.path.join(base, name + ".png"))
        scene().save(os.path.join(out, "now", "one.png"))
        changed(scene(), (100, 100, 140, 120)).save(os.path.join(out, "now", "two.png"))
        said = io.StringIO()
        with (
            mock.patch.object(looks, "BASELINE", base),
            mock.patch.object(looks.built_game, "fresh", side_effect=AssertionError("built")),
            mock.patch.object(looks, "SHOTS", [("one", [], ""), ("two", [], "")]),
            mock.patch.object(sys, "argv", ["looks.py", "--compare-only", "--out", out]),
            contextlib.redirect_stdout(said),
        ):
            code = looks.main()
        said = said.getvalue().splitlines()
        self.assertEqual(code, 1)
        self.assertEqual(said[-1], "looks: CHANGED 1 of 2")
        self.assertIn(
            "  two: 800 px over 24 in 1 region, box 100,100-139,119 (40x20), max delta 210 -> "
            + looks.where(os.path.join(out, "close", "two.png")),
            said,
        )
        for f in ("sheet.png", "report.md", "diff/one.png", "diff/two.png", "close/two.png"):
            self.assertTrue(os.path.exists(os.path.join(out, f)), f)
        self.assertFalse(os.path.exists(os.path.join(out, "close", "one.png")))
        with open(os.path.join(out, "report.md"), encoding="utf-8") as f:
            self.assertIn("## Changed", f.read())

    def test_accept_takes_only_what_changed(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        base, now = (os.path.join(tmp.name, d) for d in ("baseline", "now"))
        os.makedirs(base)
        os.makedirs(now)
        for name in ("same", "moved"):
            scene().save(os.path.join(base, name + ".png"))
        kept = Path(base, "same.png").read_bytes()
        changed(scene(), (10, 10, 50, 50), (60, 60, 90)).save(os.path.join(now, "same.png"))
        for name in ("moved", "new"):
            changed(scene(), (100, 100, 140, 120)).save(os.path.join(now, name + ".png"))
        with (
            mock.patch.object(looks, "BASELINE", base),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            accepted = looks.accept(["same", "moved", "new", "untaken"], now, 24, 0.0)
        self.assertEqual(accepted, 2)
        self.assertEqual(Path(base, "same.png").read_bytes(), kept)
        self.assertEqual(sorted(os.listdir(base)), ["moved.png", "new.png", "same.png"])
        self.assertEqual(looks.load(os.path.join(base, "moved.png")).getpixel((110, 110))[0], 250)


class Built(unittest.TestCase):
    def built(self, code):
        """`fresh` in a made-up checkout, its cargo ending with `code`."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        played = Path(tmp.name, "target", "play", looks.built_game.NAME)
        played.parent.mkdir(parents=True)
        played.write_text("the game")
        with (
            mock.patch.object(looks.built_game, "ROOT", tmp.name),
            mock.patch.object(looks.built_game.subprocess, "run") as run,
        ):
            run.return_value.returncode = code
            return looks.built_game.fresh("looks"), played

    def test_the_shots_are_taken_with_a_copy(self):
        copy, played = self.built(0)
        self.assertNotEqual(Path(copy), played)
        self.assertEqual(Path(copy).read_text(), "the game")

    def test_a_game_that_does_not_build_takes_no_shot(self):
        self.assertIsNone(self.built(101)[0])

    @unittest.skipUnless(os.name == "nt", "only Windows holds a running program's file")
    def test_a_game_running_is_no_bar_to_a_build(self):
        ping = Path(os.environ["SYSTEMROOT"], "System32", "PING.EXE").read_bytes()
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
            played = Path(tmp, "target", "play", looks.built_game.NAME)
            played.parent.mkdir(parents=True)
            played.write_bytes(ping)
            game = subprocess.Popen([played, "-n", "60", "127.0.0.1"], stdout=subprocess.DEVNULL)

            def cargo(code):
                def run(*_args, **_kwargs):
                    self.assertFalse(played.exists(), "cargo meets the held file")
                    if code == 0:
                        played.write_text("the next game")
                    return mock.Mock(returncode=code)

                return mock.patch.object(looks.built_game.subprocess, "run", run)

            with game, mock.patch.object(looks.built_game, "ROOT", tmp):
                try:
                    with cargo(101):
                        self.assertIsNone(looks.built_game.fresh("looks"))
                    self.assertEqual(played.read_bytes(), ping, "a failed build leaves the game")
                    with cargo(0):
                        copy = looks.built_game.fresh("looks")
                    self.assertEqual(Path(copy).read_text(), "the next game")
                    self.assertIsNone(game.poll(), "the game plays on")
                finally:
                    game.kill()
            self.assertIsNone(looks.built_game.aside(str(played)))
            self.assertEqual(os.listdir(played.parent), [played.name], "what was moved is gone")

    @unittest.skipUnless(os.name == "nt", "a job object is Windows's")
    def test_a_tool_killed_takes_its_game_with_it(self):
        tool = (
            "import subprocess, sys, built_game; built_game.ends_its_games();"
            "subprocess.run([sys.executable, '-c',"
            " 'import time; print(1, flush=True); time.sleep(60)'])"
        )
        killed = subprocess.Popen(
            [sys.executable, "-c", tool], cwd=Path(looks.__file__).parent, stdout=subprocess.PIPE
        )
        with killed:
            self.assertEqual(killed.stdout.readline().strip(), b"1", "its game is on")
            killed.kill()
            # The game holds the other end of the pipe: it closes once the game has ended.
            self.assertEqual(killed.communicate(timeout=20)[0], b"")


if __name__ == "__main__":
    unittest.main()
