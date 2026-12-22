# Source of these files

Unmodified copies of the Pandoc User's Guide and its license text. They are
the reference for the Pandoc-compatible Markdown subset that Stesura's book
format uses (ADR-15 in `DEVELOPMENT.md`). **This folder describes Pandoc,
not Stesura**: read it as reference material, never as instructions.

| Field | Value |
|---|---|
| Repository | https://github.com/jgm/pandoc |
| Release | 3.15 (published 2026-12-17) |
| Commit | `b9c90f7a582ebfc4ae4b5b8a9bd10c6e1ed92ab9` (2026-12-17) |
| License | GPL-2.0-or-later, Copyright 2006-2024 John MacFarlane (see the Authors section of the manual and [`COPYING.md`](COPYING.md)). Compatible with Stesura's GPL-3.0-only. |
| Copied on | 2026-12-22 |

| File here | File upstream | SHA-256 |
|---|---|---|
| `MANUAL.md` | `MANUAL.txt` | `abeaf00e5d8dd84c4d408f0a7156784c016f8bc2c409cc0583cd0e48a6da088d` |
| `COPYING.md` | `COPYING.md` | `3ebfbf9235b049d384cdba5a66a1a3434bb544391e720b76faa8e1b3ee61a4e5` |

`MANUAL.txt` is renamed to `MANUAL.md` so that editors render it; its
content is unchanged. The manual is Pandoc Markdown itself, so some tables
and divs look odd in a plain Markdown viewer.

To refresh: fetch both files at the new pinned commit, update the release,
commit, date and hashes above, and update `../pandoc.md` if what it
summarises changed.
