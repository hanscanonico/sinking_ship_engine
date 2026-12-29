#!/usr/bin/env python3
"""The sheet tool, on made-up pictures (no game, no GPU): `python tools/test_sheet.py`."""

import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sheet

RED, GREEN, BLUE = (220, 30, 30), (30, 200, 30), (30, 30, 220)


class Sheets(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)

    def picture(self, name, colour=RED, size=(320, 180)):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        Image.new("RGB", size, colour).save(path)
        return path

    def film(self, name, numbers, colour=RED):
        for n in numbers:
            self.picture(f"{name}/{n:06}.png", colour)
        return self.root / name

    def run_sheet(self, *args):
        """The exit code, what was printed, and the sheet if one was made."""
        out = self.root / "made" / "sheet.png"
        said = io.StringIO()
        with contextlib.redirect_stdout(said), contextlib.redirect_stderr(said):
            code = sheet.main([*map(str, args), "--out", str(out)])
        if not out.exists():
            return code, said.getvalue(), None
        with Image.open(out) as im:
            return code, said.getvalue(), im.convert("RGB")

    def numbers(self, arg):
        return [sheet.number_of(p.path) for p in sheet.pictures_of(str(arg))]

    def near(self, seen, colour):
        self.assertTrue(all(abs(a - b) < 12 for a, b in zip(seen, colour)), (seen, colour))

    def test_frames_go_by_the_number_in_their_name(self):
        film = self.film("rec", range(5, 65))
        self.assertEqual(self.numbers(f"{film}#39,7"), [39, 7])
        self.assertEqual(self.numbers(f"{film}#10-30/10"), [10, 20, 30])
        self.assertEqual(self.numbers(f"{film}#62-"), [62, 63, 64])
        self.assertEqual(self.numbers(f"{film}#40-/10,5"), [40, 50, 60, 5])

    def test_a_folder_alone_is_spread_from_its_first_frame_to_its_last(self):
        numbers = self.numbers(self.film("rec", range(1, 101)))
        self.assertEqual((len(numbers), numbers[0], numbers[-1]), (12, 1, 100))
        self.assertEqual(self.numbers(self.film("short", [3, 4])), [3, 4])

    def test_a_frame_not_there_is_told_with_those_that_are(self):
        code, said, made = self.run_sheet(f"{self.film('rec', range(1, 9))}#4,12")
        self.assertEqual((code, made), (2, None))
        self.assertIn("no frame 12", said)
        self.assertIn("1 to 8", said)

    def test_every_missing_picture_is_told_and_no_sheet_made(self):
        code, said, made = self.run_sheet(self.picture("a.png"), "no/b.png", "no/c.png")
        self.assertEqual((code, made), (2, None))
        self.assertIn("b.png", said)
        self.assertIn("c.png", said)

    def test_a_picture_not_written_to_its_end_is_told(self):
        whole = self.picture("a.png", size=(900, 900)).read_bytes()
        cut = self.root / "cut.png"
        cut.write_bytes(whole[: len(whole) // 2])
        code, said, made = self.run_sheet(cut)
        self.assertEqual((code, made), (2, None))
        self.assertIn("cut.png", said)

    def test_a_glob_takes_pictures_only(self):
        self.picture("b.png")
        self.picture("a.png")
        (self.root / "log.jsonl").write_text("{}")
        found = sheet.pictures_of(str(self.root / "*"))
        self.assertEqual([p.path.name for p in found], ["a.png", "b.png"])

    def test_a_part_is_cut_in_pixels_or_in_shares(self):
        path = self.picture("a.png", BLUE, (400, 200))
        with Image.open(path) as im:
            im = im.copy()
        im.paste(GREEN, (200, 100, 400, 200))
        im.save(path)
        for part in ("200,100,400,200", "0.5,0.5,1,1"):
            code, _, made = self.run_sheet(f"{path}@{part}", "--bare")
            self.assertEqual((code, made.size), (0, (800, 400)))
            self.near(made.getpixel((2, 2)), GREEN)

    def test_a_part_of_its_own_wins_over_the_crop_of_all(self):
        path = self.picture("a.png")
        self.assertEqual(sheet.pictures_of(f"{path}@0,0,9,9", (1, 1, 5, 5))[0].crop, (0, 0, 9, 9))
        self.assertEqual(sheet.pictures_of(str(path), (1, 1, 5, 5))[0].crop, (1, 1, 5, 5))

    def test_a_part_outside_its_picture_is_told(self):
        path = self.picture("a.png")
        for part in ("0,0,900,100", "50,50,50,90", "90,0,10,50"):
            code, _, made = self.run_sheet(f"{path}@{part}")
            self.assertEqual((code, made), (2, None), part)

    def test_a_path_holding_the_signs_is_taken_as_written(self):
        self.assertEqual(self.numbers(self.film("take#2", [7])), [7])
        path = self.picture("a@1,2,3,4/b.png").parent
        self.assertIsNone(sheet.pictures_of(str(path))[0].crop)

    def test_films_of_as_many_frames_stay_in_step(self):
        old, new = self.film("old/eyes", range(1, 4), RED), self.film("new/eyes", range(1, 4), BLUE)
        _, said, made = self.run_sheet(old, new, "--bare")
        self.assertIn("3 a row", said)
        self.near(made.getpixel((made.width // 2, 5)), RED)
        self.near(made.getpixel((made.width // 2, made.height - 5)), BLUE)

    def test_the_sheet_stays_within_its_bounds(self):
        for size in ((1920, 1080), (1080, 1920), (300, 40)):
            for n in (1, 2, 5, 12, 40):
                sizes = [size] * n
                laid = sheet.best_layout(sizes, [n], 0, 1960, 1470, sheet.LABEL)
                made = sheet.drawn([Image.new("RGB", size)] * n, ["name"] * n, laid)
                self.assertLessEqual(made.width, 1960, (size, n))
                self.assertLessEqual(made.height, 1470 + len(laid.rows), (size, n))

    def test_a_small_part_is_enlarged_four_times_at_most(self):
        _, said, made = self.run_sheet(self.picture("a.png", size=(50, 20)), "--bare")
        self.assertEqual(made.size, (200, 80))
        self.assertIn("x4", said)

    def test_names_keep_what_differs(self):
        def named(*paths):
            return sheet.names_of([sheet.Picture(Path(p)) for p in paths])

        self.assertEqual(
            named("out/old/rec/000039.jpg", "out/new/rec/000041.jpg"), ["old 39", "new 41"]
        )
        self.assertEqual(named("before/deck.png", "after/deck.png"), ["before", "after"])
        self.assertEqual(named("out/deck.png"), ["deck"])
        same = [
            sheet.Picture(Path("a.png"), (0, 0, 9, 9)),
            sheet.Picture(Path("a.png"), (5, 0, 9, 9)),
        ]
        self.assertEqual(sheet.names_of(same), ["a @0,0,9,9", "a @5,0,9,9"])

    def test_a_long_name_loses_its_start(self):
        font = sheet.ImageFont.load_default(sheet.TEXT)
        shown = sheet.fitted("a very long folder name 39", font, 80)
        self.assertTrue(shown.startswith("…") and shown.endswith("39"))
        self.assertLessEqual(font.getlength(shown), 80)

    def test_the_sheet_never_lands_on_a_picture_it_shows(self):
        path = self.picture("a.png")
        before = path.read_bytes()
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(sheet.main([str(path), "--out", str(path)]), 2)
        self.assertEqual(path.read_bytes(), before)


if __name__ == "__main__":
    unittest.main()
