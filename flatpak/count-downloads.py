"""Add today's download count of the beta's installation file to a CSV file.

Usage: count-downloads.py <csv> <date> < <release as JSON, from the API of GitHub>

GitHub keeps one number for a file, and starts it again when the file is replaced. A row
keeps that number with the id of the file, and the total over every file so far.
"""
import csv
import json
import pathlib
import sys

ASSET = "stesura-beta.flatpakref"
FIELDS = ["date", "total", "file", "file_downloads"]


def next_row(rows, release, date):
    """The row of `date`, after `rows`, for the installation file of `release`."""
    asset = next(a for a in release["assets"] if a["name"] == ASSET)
    file, downloads = str(asset["id"]), asset["download_count"]
    total = downloads
    if rows:
        last = rows[-1]
        counted = int(last["file_downloads"]) if last["file"] == file else 0
        total = int(last["total"]) + downloads - counted
    return {"date": date, "total": total, "file": file, "file_downloads": downloads}


def main(path, date):
    path = pathlib.Path(path)
    rows = list(csv.DictReader(path.read_text().splitlines())) if path.exists() else []
    rows.append(next_row(rows, json.load(sys.stdin), date))
    with path.open("w", newline="") as file:
        writer = csv.DictWriter(file, FIELDS, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main(*sys.argv[1:])
