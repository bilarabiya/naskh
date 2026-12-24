import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np

from naskh.lines import split
from naskh.output import brackets, convert, digits, order, turn
from naskh.reader import Glyph, Shape
from naskh.shapes import Digits
from naskh.solve import Reading, compose, misfit, numerals, stray, worth

HERE = Path(__file__).parent


def line(*parts, gap=3.0):
    glyphs, shapes, readings, x = [], {}, {}, 500.0
    for part in parts:
        if part == " ":
            x -= gap
            glyphs.append(Glyph(("f", " "), " ", x, 0.0, gap, 12.0, len(glyphs)))
            shapes[("f", " ")] = Shape(None, True)
            continue
        x -= 5
        glyphs.append(Glyph(("f", part), part, x, 0.0, 5.0, 12.0, len(glyphs)))
        shapes[("f", part)] = Shape(None, False)
        readings[("f", part)] = Reading(part, "", 99.0, False)
    return order(split(glyphs, shapes), readings)


class Lines(unittest.TestCase):
    def test_words_are_split_at_wide_spaces(self):
        self.assertEqual(line("ك", "ت", "ا", "ب", " ", "ج", "د"), "كتاب جد")

    def test_spaces_with_no_room_do_not_cut_a_word(self):
        self.assertEqual(line("ك", "ت", " ", "ا", "ب", gap=0.0), "كتاب")

    def test_a_squeezed_line_keeps_its_spaces(self):
        parts = " ".join(["من", "عن", "في", "كل", "هو"])
        self.assertEqual(line(*parts, gap=0.0), "من عن في كل هو")

    def test_numbers_read_from_the_left(self):
        self.assertEqual(line("ع", "ا", "م", " ", "6", "\u0032", "0", "2"), "عام 2026")

    def test_latin_words_read_from_the_left(self):
        self.assertEqual(turn(["c", "b", "a"]), ["a", "b", "c"])


class Text(unittest.TestCase):
    def test_brackets_face_the_right_way(self):
        self.assertEqual(brackets(")أ("), "(أ)")

    def test_digits_of_one_number_are_one_kind(self):
        self.assertEqual(digits("٢٠2٦"), "٢٠٢٦")

    def test_separate_hamza_joins_its_letter(self):
        self.assertEqual(compose("ا\u0654"), "أ")

    def test_stray_symbols(self):
        self.assertTrue(stray("§"))
        self.assertTrue(stray("b"))
        self.assertFalse(stray("«"))
        self.assertFalse(stray("ب"))

    def test_dots_must_agree(self):
        traits = np.array([0, 0, 0, 0, 0, 0.2, 0], np.float32)
        self.assertEqual(misfit("ت", traits), 0)
        self.assertGreater(misfit("ب", traits), 0)


class Numbers(unittest.TestCase):
    def test_a_digit_is_checked_against_its_drawing(self):
        library = Digits.load()
        at = {place: int(np.flatnonzero(library.places == place)[0]) for place in range(10, 20)}
        shapes = {("f", n): Shape((library.pictures[at[10 + n]], library.traits[at[10 + n]], 0.5), False) for n in range(10)}
        recorded = {("f", n): str(n) for n in range(10)}
        self.assertEqual(numerals(shapes, recorded), {})
        recorded["f", 5] = "2"
        self.assertEqual({key: r.text for key, r in numerals(shapes, recorded).items()}, {("f", 5): "5"})

    def test_letters_of_a_list(self):
        self.assertGreater(worth("(ج)", {}), worth("بج)", {}))


class Command(unittest.TestCase):
    def run_on(self, data):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder, "file.pdf")
            path.write_bytes(data)
            return subprocess.run([sys.executable, "-m", "naskh", str(path)], capture_output=True, text=True)

    def test_a_file_that_is_not_a_pdf(self):
        done = self.run_on(b"hello")
        self.assertEqual(done.returncode, 1)
        self.assertIn("is not a whole PDF file", done.stderr)
        self.assertNotIn("Traceback", done.stderr)


class Whole(unittest.TestCase):
    def test_a_page_whose_dots_are_separate_pieces(self):
        pages, _ = convert(HERE / "sample.pdf")
        found = " ".join(line for page in pages for line in page).split()
        self.assertEqual(found, (HERE / "sample.txt").read_text(encoding="utf-8").split())


if __name__ == "__main__":
    unittest.main()
