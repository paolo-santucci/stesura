# Fonts of Stesura

The body fonts and the initials of design bible 4.3. `data/install.sh` installs the font files under `share/stesura/fonts` and the licences under `share/licenses/io.github.paolosantucci.Stesura/fonts`. GTK and the Typst compiler read the same files, so the page on the screen, the preview and the PDF show the same letters (EDT-04, EDT-06).

Each folder has the four styles that a book needs, as static files, because Typst 0.13 does not read variable fonts. `SHA256SUMS` names every file; `tests/test_packaging.py` checks it.

| Folder | Font | Source | Licence |
|---|---|---|---|
| `gelasio` | Gelasio 1.008 | `SorkinType/Gelasio` at `9228e69b160d79f33950e026293f6e13ba9780d0` | OFL 1.1 |
| `tex-gyre-pagella` | TeX Gyre Pagella 2.501 | Ubuntu package `fonts-texgyre` 20180621-6 | GUST Font License |
| `libre-baskerville` | Libre Baskerville 2.005 | `impallari/Libre-Baskerville` at `d20160cfa0ac4c532327f85b3ca4054acf92ed38` | OFL 1.1, reserved name |
| `source-serif` | Source Serif 4 4.005 | `adobe-fonts/source-serif` at `80d3f8894c09c937bebfa9011247d2e1c79fd6f4` | OFL 1.1, reserved name |
| `jost` | Jost 3.7 | `indestructible-type/Jost` at `35f141c970538f1ed0f235789c19156b3ce2a762` | OFL 1.1 |
| `quattro` | Stesura Quattro, from iA Writer Quattro S 2.000 | `iaolo/iA-Fonts` at `c6588670c71e9ac628acc27b72cde4bf12726b7f` | OFL 1.1, reserved name |
| `libre-bodoni` | Libre Bodoni 2.005, for the Literary initial | `googlefonts/Libre-Bodoni` at `37d048938a8a32e6ba3992072cb3857659a7828f` | OFL 1.1 |
| `tex-gyre-chorus` | TeX Gyre Chorus 2.003, for the Fantasy initial | Ubuntu package `fonts-texgyre` 20180621-6 | GUST Font License |

All files are unchanged except those of `quattro`. The bold styles of iA Writer Quattro S declare the weight of the regular ones, so no program can tell them apart by weight and bold text would come out plain. `quattro/rename.py` corrects that number. The licence keeps the name "iA Writer" for the unchanged fonts, so the changed copy is called Stesura Quattro, and Quattro in Preferences.
