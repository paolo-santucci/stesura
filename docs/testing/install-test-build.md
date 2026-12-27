# Install the release-profile test build

This is a development, not release build. It exists so the owner can run the one checklist, [owner-check-2.md](owner-check-2.md), on real GNOME. The user-test candidate is commit b027193, which replaces a54f75a, its bundle is in [this Flatpak run](https://github.com/paolo-santucci/stesura/actions/runs/51918021968) (run id 51918021968), and its evidence is under "The second candidate commit" in [DEVELOPMENT.md](../../DEVELOPMENT.md); what the candidate cannot do is in [known-limitations.md](known-limitations.md). It is not a product release, it carries no stability promise and it must never hold a real manuscript. The data format is not frozen.

The bundle is built by the `Stesura Flatpak` workflow (`.github/workflows/flatpak.yml`) from the release profile (`cargo build --frozen --release --features cards,page-views,focus-mode`, see `flatpak/io.github.paolosantucci.Stesura.json`). The optional modules in it are off until you turn them on in Preferences, page Features. Nothing in this document is built or installed by the repository's own tests.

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

Do not use `--system`. The application id is `io.github.paolosantucci.Stesura`.

## 3. Know where the library lives

The development build keeps its library apart from any real data, under the name `stesura-development`:

    ~/.var/app/io.github.paolosantucci.Stesura/data/stesura-development/library

Nothing outside that directory is written by the application. Your real documents, and any other library, stay untouched. Do not point the application at a real manuscript.

## 4. Run it once

```sh
flatpak run io.github.paolosantucci.Stesura
```

Close the window again. This creates the library directory.

## 5. Copy in the synthetic long book

The fixture is a deterministic synthetic book of 100 chapters and 150,000 words, written by an example program of the core crate. Run this from the repository root. The target directory must not exist yet and its parent must.

```sh
cargo run --locked --release -p stesura-core --example long_book -- <fixture-dir>
mkdir -p ~/.var/app/io.github.paolosantucci.Stesura/data/stesura-development/library/books
cp -r <fixture-dir>/books/. ~/.var/app/io.github.paolosantucci.Stesura/data/stesura-development/library/books/
```

Start the application again with the command of step 4. The long book is in the library. Book and chapter identifiers differ from run to run, the text does not.

For a longer book with cards on the Corkboard, add the word `large` after `<fixture-dir>`: 200,000 words and 500 sections with a sketch.

## 6. Run the checklist

Follow [owner-check-2.md](owner-check-2.md), which includes the rows of owner check 1. Every result field is yours to fill. The build does not fill any of them and the check stays open until you record an outcome.

## 7. Uninstall

```sh
flatpak uninstall --user --delete-data io.github.paolosantucci.Stesura
```

`--delete-data` removes the development library with the synthetic books. Delete the fixture directory and the downloaded bundle directory yourself.

## Limits of this build

- Development, not release: no signing, no update channel, no support promise.
- The licences of everything in the bundle are below `/app/share/licenses/`, first `io.github.paolosantucci.Stesura/README.md`.
- Typing and scrolling feel on your hardware, IBus, Orca and the Wayland session are observed by you in the checklist. Automated runs under Xvfb and the Flatpak sandbox smoke do not stand in for them.
