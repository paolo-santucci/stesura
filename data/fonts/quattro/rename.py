#!/usr/bin/env python3
"""Make the four files of Stesura Quattro from those of iA Writer Quattro S.

    rename.py SOURCE_DIRECTORY OUTPUT_DIRECTORY      needs fontTools

The bold files of the source say that they have the weight of the regular ones, so
neither GTK nor Typst can choose them. Only that number and the names change: the
licence reserves the name "iA Writer" to the unchanged fonts.
"""
import pathlib
import sys

from fontTools.ttLib import TTFont

STYLES = {"Regular": 400, "Italic": 400, "Bold": 700, "BoldItalic": 700}
FAMILY, UNIQUE, FULL, POSTSCRIPT, DESCRIPTION = 1, 3, 4, 6, 10


def main(source, output):
    for style, weight in STYLES.items():
        font = TTFont(source / f"iAWriterQuattroS-{style}.ttf", recalcTimestamp=False)
        font["OS/2"].usWeightClass = weight
        spoken = "Bold Italic" if style == "BoldItalic" else style
        new = {
            FAMILY: "Stesura Quattro",
            UNIQUE: f"2.000;Stesura;StesuraQuattro-{style}",
            FULL: f"Stesura Quattro {spoken}",
            POSTSCRIPT: f"StesuraQuattro-{style}",
            DESCRIPTION: "A changed copy: names, and the weight of the bold styles.",
        }
        for name, text in new.items():
            font["name"].setName(text, name, 3, 1, 0x409)
            font["name"].setName(text, name, 1, 0, 0)
        font.save(output / f"StesuraQuattro-{style}.ttf")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(*map(pathlib.Path, sys.argv[1:]))
