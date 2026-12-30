# Install the release-profile test build

This is a development, not release build. It exists so the owner can run the one checklist, [owner-check-2.md](owner-check-2.md), on real GNOME. The user-test candidate is commit 65b0a0e, which has the whole of Milestone 13 and replaces d5304a8, its bundle is in [this Flatpak run](https://github.com/paolo-santucci/stesura/actions/runs/52161144928) (run id 52161144928), and its evidence is under "Milestone 13: the third candidate for the user test" in [DEVELOPMENT.md](../../DEVELOPMENT.md); what the candidate cannot do is in [known-limitations.md](known-limitations.md). It is not a product release and it carries no stability promise. Since Milestone 13 the data format is frozen: a later change converts the books after a backup ([FILE-FORMAT.md](../FILE-FORMAT.md)). Use synthetic books until the checklist is done, and then keep a copy of a real manuscript outside the library as well.

The bundle is built by the `Stesura Flatpak` workflow (`.github/workflows/flatpak.yml`) from the release profile (`cargo build --frozen --release --features cards,chapter-notes,covers,focus-mode,footnotes,goals,litrpg,more-exports,page-views,poetry,vim-keys`, see `flatpak/io.github.paolo_santucci.Stesura.json`). The optional modules in it are off until you turn them on in Preferences, page Features. Nothing in this document is built or installed by the repository's own tests.

To follow the newest build instead, with updates, use the [beta channel](../BETA.md). This page is for testing the bundle of one exact commit, which does not update.

## What you need

- A computer with an x86_64 processor. The bundle is built for it only.
- A GNOME session with Flatpak and the Flathub or GNOME runtime remotes configured for your user.
- The GitHub CLI (`gh`), logged in, to download the CI artifact. A browser download of the same artifact from the workflow run page works as well.
- The commit and the workflow run you were told to test. Record both in the session record of the checklist.
- To build the synthetic fixture: the repository with a Rust toolchain, or the development container described in [CONTAINER.md](../../CONTAINER.md).

## 1. Download the bundle

Replace `<run-id>` with the id of a successful `Stesura Flatpak` run on the commit under test and `<new-empty-dir>` with a directory that does not hold anything else.

```sh
gh run download <run-id> -n stesura-development-flatpak -D <new-empty-dir>
cd <new-empty-dir>
sha256sum -c stesura-development.flatpak.sha256
```

The checksum command must print `OK`. Stop if it does not.

## 2. Install for your user only

```sh
flatpak install --user --bundle stesura-development.flatpak
```

Do not use `--system`. The application id is `io.github.paolo_santucci.Stesura`.

### If you have a build with the old id

The builds from 24 to 29 December 2026 made before the change of the id, the user-test candidate 65b0a0e among them, have the id `io.github.paolosantucci.Stesura`. Use that id in the commands of this page when you test one of them. For the system a build with the new id is another application, installed beside the old one:

- The books in your documents are not touched. The new application asks for the folder again at its first start: choose the same one.
- The settings start again. To keep them, close both applications and, before the first start of the new one, copy them:

  ```sh
  mkdir -p ~/.var/app/io.github.paolo_santucci.Stesura
  cp -a ~/.var/app/io.github.paolosantucci.Stesura/{config,data} ~/.var/app/io.github.paolo_santucci.Stesura/
  ```

  Permission for a folder outside your documents is not copied: choose that folder again.
- Remove the old application with `flatpak uninstall --user io.github.paolosantucci.Stesura`. Add `--delete-data` only when nothing you need is in `~/.var/app/io.github.paolosantucci.Stesura/`: an early build kept its library there.

## 3. Know where the library lives

The first start proposes `Stesura` in your documents (`~/Documents/Stesura`, `~/Documenti/Stesura` on an Italian system). It is the only folder the application may use without asking; you can choose another. If that folder exists already and holds something you care about, move it away before the test.

An earlier test build kept its library in `~/.var/app/io.github.paolo_santucci.Stesura/data/stesura-development/library`. If you have one there, this build opens it and offers to choose a visible folder. The settings of this computer are below `~/.var/app/io.github.paolo_santucci.Stesura/`.

## 4. Run it once

```sh
flatpak run io.github.paolo_santucci.Stesura
```

Go through the first start and close the window. This creates the folder of the library.

## 5. Copy in the synthetic long book

The fixture is a deterministic synthetic book of 100 chapters and 150,000 words, written by an example program of the core crate. Run this from the repository root. The target directory must not exist yet and its parent must.

```sh
cargo run --locked --release -p stesura-core --example long_book -- <fixture-dir>
cp -r <fixture-dir>/books/. "$(xdg-user-dir DOCUMENTS)/Stesura/books/"
```

Start the application again with the command of step 4. The long book is in the library. Book and chapter identifiers differ from run to run, the text does not.

For a longer book with cards on the Corkboard, add the word `large` after `<fixture-dir>`: 200,000 words and 500 sections with a sketch.

## 6. Run the checklist

Follow [owner-check-2.md](owner-check-2.md), which includes the rows of owner check 1. Every result field is yours to fill. The build does not fill any of them and the check stays open until you record an outcome.

## 7. Uninstall

```sh
flatpak uninstall --user --delete-data io.github.paolo_santucci.Stesura
```

`--delete-data` removes the settings, and the library of an earlier build if there is one. The library in your documents stays: delete the synthetic books there yourself, and only those. Delete the fixture directory and the downloaded bundle directory yourself.

## Limits of this build

- Development, not release: the bundle is not signed and does not update, and there is no support promise.
- The licences of everything in the bundle are below `/app/share/licenses/`, first `io.github.paolo_santucci.Stesura/README.md`.
- Typing and scrolling feel on your hardware, IBus, Orca and the Wayland session are observed by you in the checklist. Automated runs under Xvfb and the Flatpak sandbox smoke do not stand in for them.
