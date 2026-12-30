---
ref: manual-help
order: 13
title: "Troubleshooting"
seo_title: "Stesura troubleshooting: saving, updates and known limits"
description: "What to do when a book was changed by another program, a save fails, an update is missing or a command is not there."
---
## The book changed elsewhere

Another program, or a synchronized folder, changed a file while you had unsaved text. Stesura writes nothing and asks you:

- **Keep My Text** saves what is on the screen.
- **Load the File and Reapply My Edits** takes the version on the disk and adds your changes to it.

If you are not sure, use **Copy All Text** first and paste it somewhere safe.

## The text is not saved

The corner says **Not saved** when the disk is full, the folder is read-only or the disk was removed. Fix the cause and press **Try Again**. Do not close the window before you do, or copy the text first.

## Recovery required

The computer stopped in the middle of a save. Open the book: Stesura finishes the save or keeps both versions. In that case the second one is in the `conflicts` folder of the book.

## The library is not available

The folder was moved, or it is on a disk that is not connected. Connect the disk and press **Try Again**, or choose the new place of the folder.

## I cannot find a command

It may belong to a feature that is off. Look in Preferences › [Features](../optional-features/).

## A deleted book stays on the shelf

The Flatpak can use the system trash only for the `Stesura` folder in your documents. In another folder, delete the folder of the book with your file manager.

## No update arrives

Updates come from the software center, or with this command:

```sh
flatpak update
```

If you installed Stesura from a downloaded `.flatpak` file, it has no address to update from. [Install it from the link](../../install/) once.

## Known limits of the beta

- Dragging text on the page loses the placeholders in it. Cut and paste keeps them.
- Find does not search notes, Darlings and footnotes.
- The spelling check knows English and Italian only.
- The words of a chapter heading, such as "Chapter One", follow the language of the interface, not that of the book.
- Exported files were not tried yet in Microsoft Word, Apple Books or on a Kindle.

## Report a problem

Write on the [issue list](https://github.com/paolo-santucci/stesura/issues), in English or in Italian: what you did, what you expected, what happened. Do not attach your manuscript. A few invented lines that show the problem are enough.
