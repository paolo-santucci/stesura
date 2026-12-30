---
ref: manual-backups
order: 7
title: "Snapshots, backups and files"
seo_title: "Snapshots and backups: earlier versions of your book"
description: "Go back to an earlier version of a chapter or of the book, find the daily backups, and open the files without Stesura."
---
## Snapshots

A snapshot is the book as it was at one moment. Stesura takes one before the first change of each day. Take another whenever you want with <kbd>Ctrl+S</kbd>, for example before a large cut.

To look at them, choose **Snapshots…** in the menu. They are listed in the margin; click one to open it. The words that are no longer in the book are marked.

{% include shot.html name="snapshot" alt="A snapshot of a chapter: the sentence that was deleted later is highlighted." %}

- **Restore This Chapter** replaces the chapter you are reading.
- **Restore Whole Book** replaces everything.
- **Copy to Darlings** keeps only the passage you selected.

Before it restores, Stesura takes a snapshot of the present state, so you can change your mind. A snapshot holds the text, the titles and the order of the chapters. It does not hold notes, Darlings or sketches.

## Backups

Once a day, while it is open, Stesura packs the library in a ZIP file with the date in its name, and keeps the last 14. They are in the `backups` folder of the library. Preferences › General shows the last one and lets you choose another folder, for example one that you copy to another disk.

Snapshots are not in the backup.

To go back to a backup, unpack the ZIP into a new, empty folder and choose that folder in Preferences › General › Library Folder.

A backup on the same disk does not help if the disk breaks. Keep a copy on another disk or on another computer too.
{: .note data-label="One more copy"}

## The files

Your library is a normal folder. Each book is inside `books`, with one Markdown file for each chapter:

```text
Stesura/
  books/
    0197…/
      book.toml        title and order of the chapters
      manuscript/      the text, one file for each chapter
      notes/           the notes
      darlings/        the passages you cut
      history/         the snapshots
```

Files have a code for a name, so a new title never moves them. The [description of the format](https://github.com/paolo-santucci/stesura/blob/main/docs/FILE-FORMAT.md) has all the details.

## Changes made by another program

If a file changes while the book is open, because of another editor or a synchronized folder, Stesura notices and asks before it writes. See [Troubleshooting](../troubleshooting/#the-book-changed-elsewhere).
