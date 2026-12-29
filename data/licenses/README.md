# Licence inventory

What the Flatpak of Stesura contains besides its own code, and under which licence (NFR-08). Stesura itself is GPL-3.0-only, in `LICENSE`. `data/install.sh` installs `LICENSE`, this folder, the font texts and the dictionary texts under `share/licenses/io.github.paolo_santucci.Stesura/`.

| Part | Version | Licence | Texts |
|---|---|---|---|
| Stesura, its icons and its interface texts | the commit of the bundle | GPL-3.0-only | `LICENSE` |
| Rust crates linked into `stesura` | those of `Cargo.lock` | mostly MIT or Apache-2.0; `spellbook` MPL-2.0; Zlib and Unicode-3.0 for some | `crates.txt`, one line for each crate, then the texts |
| Rust standard library, in both programs | the pinned toolchain; for Typst the one of its release | MIT or Apache-2.0, copyright the Rust Project contributors | the two licences are in `crates.txt`; source at <https://github.com/rust-lang/rust> |
| Spelling dictionaries, inside `stesura` | see `dictionaries/README.md` | GPL-3.0, MIT and BSD style, LGPL 2.1 | folder `dictionaries` |
| Page fonts: Gelasio, Libre Baskerville, Source Serif 4, Jost, Stesura Quattro (from iA Writer Quattro), Libre Bodoni, IBM Plex Mono | see `fonts/README.md` | SIL Open Font License 1.1 | folder `fonts` |
| Manuscript fonts: Liberation Serif, Courier Prime | see `fonts/README.md` | SIL Open Font License 1.1 | folder `fonts` |
| Cover fonts: Abril Fatface, Anton, Bebas Neue, Cinzel, Josefin Sans, Oswald, Playfair Display | see `fonts/README.md` | SIL Open Font License 1.1 | folder `fonts` |
| The generated covers, a port of `covers.js` of NEO | `paolo-santucci/neo` at `f559fd1` | MIT, copyright 2026 Hugh Howey | `neo.txt` |
| Page fonts: TeX Gyre Pagella and Chorus | see `fonts/README.md` | GUST Font License | folder `fonts` |
| Typst 0.13.1, a separate program, on x86_64 only | the archive named, with its checksum, in the Flatpak manifest | Apache-2.0 | `LICENSE` and `NOTICE` of the archive, in `share/licenses/typst/` |
| Rust crates and OpenSSL inside Typst | the `Cargo.lock` of Typst 0.13.1 | permissive; three crates MPL-2.0 | `typst-crates.txt` |
| musl, the C library inside Typst | 1.2.5 for the text; the version in the Typst release is not stated by its project | MIT | `musl.txt` |
| Fonts inside Typst: Libertinus Serif 7.051 | as above | SIL Open Font License 1.1 | `typst-fonts.txt`, first section |
| Fonts inside Typst: New Computer Modern 7.0.1 (text), 4.0 and 5.3.0 (mathematics) | as above | GUST Font License 1.0 | `typst-fonts.txt`, second section |
| Fonts inside Typst: DejaVu Sans Mono 2.37 | as above | Bitstream Vera licence; the changes are in the public domain | `typst-fonts.txt`, third section |
| Colour profiles and Unicode data inside Typst | as above | see the text | `typst-fonts.txt`, last sections, and `typst-crates.txt` |

GTK, libadwaita, Pango and the other libraries of the GNOME runtime are not in the bundle: Flatpak installs them on their own, with their licences.

A PDF that Stesura makes embeds the glyphs of the fonts it uses. The licences above allow it and put no condition on the document.

The MPL-2.0 crates are used without changes. `crates.txt` and `typst-crates.txt` give the address of each source, as that licence asks.

## To bring it up to date

`typst-fonts.txt` is `NOTICE` of the crate `typst-assets` of the same version as Typst, unchanged. `musl.txt` is `COPYRIGHT` of musl, unchanged. `collect.py` writes the other two:

```sh
python3 data/licenses/collect.py --manifest Cargo.toml -p stesura --features cards,chapter-notes,covers,focus-mode,footnotes,goals,litrpg,more-exports,page-views,pen-names,poetry,screenplay,vim-keys data/licenses/crates.txt
# In a checkout of Typst at the tag of the release:
python3 data/licenses/collect.py --manifest <typst>/Cargo.toml -p typst-cli --features self-update,vendor-openssl --target x86_64-unknown-linux-musl --bundled openssl-src data/licenses/typst-crates.txt
```

CI fails when `crates.txt` does not agree with `Cargo.lock`. `tests/test_packaging.py` checks that the Typst texts are of the version in the manifest.
