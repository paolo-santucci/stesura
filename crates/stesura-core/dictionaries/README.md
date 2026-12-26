# Spelling dictionaries

Hunspell dictionaries compiled into `stesura-core` (`src/spelling/language.rs`). The `.aff` and `.dic` files are byte for byte those of LibreOffice 26.8.3.1, folder `dictionaries/`; do not edit them. The build is offline, and the application needs no dictionary of the host or of the Flatpak runtime.

| Language | Files | Version | Licence | Texts in `licenses/` |
|---|---|---|---|---|
| Italian | `it_IT` | 5.1.1, 2022-11-07, LibreItalia | GPL-3.0 | `README_it_IT.txt` (with the GPL), `it_IT_license.txt`, `it_IT_AUTHORS` |
| English (United States) | `en_US` | 2020.12.07, SCOWL | MIT and BSD style | `README_en_US.txt` |
| English (Canada) | `en_CA` | 2020.12.07, SCOWL | MIT and BSD style | `README_en_CA.txt` |
| English (Australia) | `en_AU` | 2020.12.07, SCOWL | MIT and BSD style | `README_en_AU.txt` |
| English (United Kingdom) | `en_GB` | as in LibreOffice 26.8.3.1, Marco A.G. Pinto | LGPL, no version stated; used under LGPL 2.1 | `README_en_GB.txt`, `LGPL-2.1.txt` |

All of them can be distributed inside an application under GPL-3.0-only. `data/install.sh` installs this file and the licence texts with the application.

**Source.** `libreoffice-dictionaries_26.8.3.1.orig.tar.xz` from the Ubuntu archive (`pool/main/libr/libreoffice-dictionaries/`), SHA-256 `62652a9ff21dc04f76042c72034d6920db9b054d56b4fa72151d031daaa92164`, as its `.dsc` states. `SHA256SUMS` has the sums of the files here, and `tests/test_packaging.py` checks them.

**To update.** Take the files from a newer archive, check that the licences still hold, then bring this table, the archive's checksum and `SHA256SUMS` up to date and run `cargo test -p stesura-core spelling`.
