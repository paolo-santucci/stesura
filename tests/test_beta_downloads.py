"""The daily count of the beta's downloads survives a replaced file (PKG-07)."""
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]


def release(file, downloads):
    other = {"name": "other.txt", "id": 1, "download_count": 999}
    link = {"name": "stesura-beta.flatpakref", "id": file, "download_count": downloads}
    return {"assets": [other, link]}


class BetaDownloadsTests(unittest.TestCase):
    def count(self, *days):
        """The lines of the file after one count a day."""
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder) / "downloads.csv"
            for number, day in enumerate(days, 1):
                subprocess.run(
                    [sys.executable, ROOT / "flatpak/count-downloads.py", path, f"2027-01-0{number}"],
                    input=json.dumps(day), text=True, check=True,
                )
            return path.read_text().splitlines()

    def test_each_day_adds_a_row_with_the_total(self):
        self.assertEqual(self.count(release(7, 3), release(7, 3), release(7, 10)), [
            "date,total,file,file_downloads",
            "2027-01-01,3,7,3",
            "2027-01-02,3,7,3",
            "2027-01-03,10,7,10",
        ])

    def test_a_replaced_file_does_not_start_the_total_again(self):
        lines = self.count(release(7, 10), release(8, 2), release(8, 5))
        self.assertEqual(lines[2:], ["2027-01-02,12,8,2", "2027-01-03,15,8,5"])


if __name__ == "__main__":
    unittest.main()
