"""Capture-size contract for the mockup check (AGENTS.md section 1, spec 5.4).

The mockup check compares a capture of a real run with each owner-approved mockup
at the mockup's own window size: 1440 x 900, except 27, 28 and 47 at 400 x 860. This
module holds that contract as pure functions, and reports the state of a directory
of captures named NN.png. It takes no screenshot itself: a missing capture is
"not made", never a pass.

    python3 tests/mockup_capture.py DIRECTORY
"""
import pathlib
import sys

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
WIDE = (1440, 900)
NARROW = (400, 860)
# The mockups each check compares, by the heading of its checkpoint in DEVELOPMENT.md.
CHECKS = {
    "Milestone 6A mockup check": (
        "01", "02", "03", "08", "09", "12", "21", "23", "24", "25", "26", "27", "28",
    ),
    "Milestone 7 mockup check": ("01", "08", "11", "14", "17"),
    "Milestone 8 mockup check": ("01", "15", "16"),
    # Every delivered screen once more, on the build of the first user-test candidate.
    "Milestone 12 mockup check": (
        "01", "02", "03", "08", "09", "11", "12", "14", "15", "16", "17", "21", "23", "24",
        "25", "26", "27", "28",
    ),
    "Milestone 13-E mockup check": ("10",),
    "Milestone 13-D mockup check": ("06", "07", "08"),
    "Milestone 13 library mockup check": ("18", "19", "20"),
    "Milestone 14 mockup check: footnotes": ("35",),
    "Milestone 13 mockup check: the look of the page": ("04", "05", "12", "21", "22", "23"),
    "Milestone 14 mockup check: goals and sprints": (
        "01", "13", "18", "19", "21", "27", "30", "31", "32", "33", "34",
    ),
    "Milestone 14 mockup check: the Corkboard": ("15", "40", "41", "42", "43", "44", "45"),
    "Milestone 14 mockup check: LitRPG boxes and Vim keys": ("36", "37", "38", "39", "46", "47"),
    "Milestone 14S mockup check": ("77", "78", "79", "80", "81", "83"),
    "Milestone 15 mockup check: exporting": ("08", "55", "56"),
    "Milestone 15 mockup check: agents and printers": ("73", "74", "75", "76"),
    "Milestone 15 mockup check: import of a manuscript": ("48", "49", "50", "51"),
    "Milestone 15 mockup check: alignment, fonts and reading aloud": (
        "57", "58", "59", "60", "61", "62", "63", "84",
    ),
    "Milestone 15 mockup check: Import Chapters": ("52", "53", "54"),
    "Milestone 14 mockup check: covers": ("69", "70", "71", "72", "82"),
    "Milestone 14 mockup check: pen names and bound shelves": ("64", "65", "66", "67", "68"),
}
MOCKUPS = tuple(sorted({number for numbers in CHECKS.values() for number in numbers}))
NARROW_MOCKUPS = ("27", "28", "47")


def expected_size(number):
    """The (width, height) a capture of this mockup must have."""
    return NARROW if number in NARROW_MOCKUPS else WIDE


def size_problem(number, data):
    """None when the PNG bytes have the mockup's size, else the reason they do not."""
    if data[:8] != PNG_SIGNATURE or data[12:16] != b"IHDR" or len(data) < 24:
        return "not a PNG"
    size = (int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big"))
    if size != expected_size(number):
        return f"{size[0]} x {size[1]}, expected {expected_size(number)[0]} x {expected_size(number)[1]}"
    return None


def capture_status(number, path):
    """"made" for a capture of the right size, "wrong size", or "not made" when the file is absent."""
    path = pathlib.Path(path)
    if not path.is_file():
        return "not made"
    return "wrong size" if size_problem(number, path.read_bytes()) else "made"


def main(argv):
    directory = pathlib.Path(argv[1]) if len(argv) > 1 else pathlib.Path(".")
    for number in MOCKUPS:
        print(f"{number}: {capture_status(number, directory / f'{number}.png')}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
