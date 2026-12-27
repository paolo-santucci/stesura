#!/usr/bin/env python3
"""Tests of the pure parts of capture_mockups.py; none of them starts the app."""
from pathlib import Path
import struct
import sys
import tempfile
import tomllib
import unittest
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
import capture_mockups  # noqa: E402
import mockup_capture  # noqa: E402


def xwd(width, height, pixels, bits=32):
    """A dump as Xvfb writes it: header, a window name, no colours, BGRX rows."""
    name = b"Xvfb\0"
    words = [0] * capture_mockups.XWD_HEADER_WORDS
    words[0] = 4 * capture_mockups.XWD_HEADER_WORDS + len(name)
    words[4], words[5] = width, height
    words[11], words[12] = bits, 4 * width
    words[14:17] = 0xFF0000, 0xFF00, 0xFF
    return struct.pack(f">{len(words)}I", *words) + name + pixels


class PngFromXwd(unittest.TestCase):
    def test_colours_and_size_survive(self):
        png = capture_mockups.png_from_xwd(xwd(2, 1, bytes([3, 2, 1, 0, 6, 5, 4, 0])))
        self.assertTrue(png.startswith(mockup_capture.PNG_SIGNATURE))
        self.assertEqual(struct.unpack(">II", png[16:24]), (2, 1))
        data = png[png.index(b"IDAT") + 4 : png.index(b"IEND") - 8]
        self.assertEqual(zlib.decompress(data), bytes([0, 1, 2, 3, 4, 5, 6]))

    def test_another_pixel_layout_is_refused(self):
        with self.assertRaises(ValueError):
            capture_mockups.png_from_xwd(xwd(1, 1, bytes(2), bits=16))


class SeedLibrary(unittest.TestCase):
    def test_the_manifest_names_every_chapter_file(self):
        with tempfile.TemporaryDirectory() as directory:
            book = capture_mockups.seed_library(Path(directory))
            manifest = tomllib.loads((book / "book.toml").read_text(encoding="utf-8"))
            titles = [chapter["title"] for chapter in manifest["chapters"]]
            self.assertEqual(titles, [title for title, _ in capture_mockups.CHAPTERS])
            for chapter in manifest["chapters"]:
                self.assertTrue((book / chapter["file"]).is_file(), chapter["title"])

    def test_a_parted_book_has_a_page_for_each_part(self):
        with tempfile.TemporaryDirectory() as directory:
            book = capture_mockups.seed_library(Path(directory), parted=True)
            manifest = tomllib.loads((book / "book.toml").read_text(encoding="utf-8"))
            parts = [page["title"] for page in manifest["chapters"] if page["kind"] == "part"]
            self.assertEqual(parts, list(capture_mockups.PARTS.values()))


class States(unittest.TestCase):
    def test_there_is_one_state_per_mockup_of_the_checks(self):
        self.assertEqual(sorted(capture_mockups.STATES), list(mockup_capture.MOCKUPS))


if __name__ == "__main__":
    unittest.main()
