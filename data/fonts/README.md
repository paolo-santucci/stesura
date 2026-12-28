# Fonts of Stesura

The body fonts and the initials of design bible 4.3. `data/install.sh` installs the font files under `share/stesura/fonts` and the licences under `share/licenses/io.github.paolo_santucci.Stesura/fonts`. GTK and the Typst compiler read the same files, so the page on the screen, the preview and the PDF show the same letters (EDT-04, EDT-06).

Each folder of a body font has the four styles that a book needs, as static files, because Typst 0.13 does not read variable fonts. `SHA256SUMS` names every file; `tests/test_packaging.py` checks it.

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
| `ibm-plex-mono` | IBM Plex Mono 2.003, the regular style, for LitRPG boxes | `google/fonts`, folder `ofl/ibmplexmono`, as it was on 2026-12-27 | OFL 1.1, reserved name |
| `courier-prime` | Courier Prime, for screenplays and the PDF of Manuscript Format | `google/fonts`, folder `ofl/courierprime`, as it was on 2026-12-28 | OFL 1.1 |
| `liberation-serif` | Liberation Serif 2.1.5, with the measures of Times New Roman, for the PDF of Manuscript Format | Ubuntu package `fonts-liberation` 1:2.1.5-3build1 | OFL 1.1, reserved name |

The generated covers of the library use seven display fonts (COV-01, design bible 6.6). Only GTK draws them, so four of them are variable files. All come from `google/fonts`, folder `ofl/`, as it was on 2026-12-26; `SHA256SUMS` pins the bytes.

| Folder | Font | Project | Licence |
|---|---|---|---|
| `abril-fatface` | Abril Fatface 1.001 | TypeTogether | OFL 1.1, reserved name |
| `anton` | Anton 2.116 | `googlefonts/AntonFont` | OFL 1.1 |
| `bebas-neue` | Bebas Neue 2.000 | `dharmatype/Bebas-Neue` | OFL 1.1 |
| `cinzel` | Cinzel 2.000, variable | `NDISCOVER/Cinzel` | OFL 1.1 |
| `josefin-sans` | Josefin Sans 2.001, variable | `ThomasJockin/JosefinSansFont-master` | OFL 1.1, reserved name |
| `oswald` | Oswald 4.103, variable | `googlefonts/OswaldFont` | OFL 1.1 |
| `playfair-display` | Playfair Display 1.203, variable, roman and italic | `clauseggers/Playfair-Display` | OFL 1.1, reserved name |

All files are unchanged except those of `quattro`. The bold styles of iA Writer Quattro S declare the weight of the regular ones, so no program can tell them apart by weight and bold text would come out plain. `quattro/rename.py` corrects that number. The licence keeps the name "iA Writer" for the unchanged fonts, so the changed copy is called Stesura Quattro, and Quattro in Preferences.
