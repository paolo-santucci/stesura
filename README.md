# Stesura

A native GNOME word processor for authors, designed to make writing a book feel as natural as writing on paper.

**Development branch: not ready for user testing or real manuscripts.** The first vertical slice supports a local library, new books, one continuous plain-prose chapter, native text editing and conservative autosave. The paginated editor and Typst experiments are retained separately in spikes/native-pagination. All NEO parity requirements remain in scope.

The site, with the manual in English and Italian, is at <https://stesura.paolosantucci.com>; its sources are in [`website/`](website/README.md).

## Download the beta

**[Download Stesura Beta](https://github.com/paolo-santucci/stesura/releases/download/beta/stesura-beta.flatpakref)** (Linux, x86_64, Flatpak): always the latest build of `main`.

Open the file with GNOME Software, or install from a terminal:

```sh
flatpak install --user --from https://github.com/paolo-santucci/stesura/releases/download/beta/stesura-beta.flatpakref
```

New builds arrive as ordinary Flatpak updates, through GNOME Software or `flatpak update`. This is a test build, not a release: keep a copy of anything you write in it. How the beta is published, and how to move to it from an older test build, is in [docs/BETA.md](docs/BETA.md).

- [Product specification v0.6](docs/SPECIFICATION.md)
- [File format of a book](docs/FILE-FORMAT.md)
- [Technical memory](DEVELOPMENT.md)
- [Implementation plan and acceptance gates](docs/IMPLEMENTATION.md)
- [Rendering spike](spikes/native-pagination/RESULTS.md)

## Development container (recommended)

The image `ghcr.io/paolo-santucci/stesura` has the pinned Rust toolchain, GTK 4, libadwaita, Pango, Typst, Pandoc, the desktop validators, gettext, Xvfb, the AT-SPI accessibility bus, flatpak-builder with the GNOME 50 runtimes, `git`, `gh`, `git-filter-repo`, `vim`, `ripgrep` and `just`; its common parts come from the `container/common` submodule ([common-container](https://github.com/paolo-santucci/common-container)). It runs with rootless Podman (SELinux on), [airtight-box](https://github.com/paolo-santucci/airtight-box) or Docker, without an IDE:

```sh
podman run -it --rm --userns=keep-id:uid=1000,gid=1000 \
    -v "$PWD":/workspace:Z -v stesura-home:/home/dev \
    ghcr.io/paolo-santucci/stesura:latest
stesura-bootstrap
```

`stesura-bootstrap` sets up git, GitHub CLI, the toolchain and the crate cache; `stesura-smoke-test --full` runs every application gate. Details: **[CONTAINER.md](CONTAINER.md)**.

## Repository layout

A Cargo workspace with two crates:

- `crates/stesura-core` (package `stesura-core`): the GTK-free domain, storage and editing-session library.
- The root package `stesura` (`src/`): the GTK 4 / libadwaita application, which depends on the core.

`spikes/native-pagination` is excluded from the workspace.

## Developer build (Linux only)

Rust stable, GTK 4 >= 4.22 and libadwaita >= 1.9 (the GNOME 50 floor, as in Ubuntu 26.04), pkg-config and a C linker. On Fedora: gcc gtk4-devel libadwaita-devel pkgconf-pkg-config. On Ubuntu: build-essential libgtk-4-dev libadwaita-1-dev pkg-config.

    CARGO_PROFILE_DEV_DEBUG=0 cargo run -j 1

Development data: the folder chosen at the first start, `Stesura` in the documents of the author unless another is chosen. A library of an earlier build stays in the XDG data directory / stesura-development / library. Do not open or store a real manuscript in this experimental build. Enter a book title, press Enter, write and return to the library using the bottom button or Alt+Left. Changes save after a pause and before returning/closing. A detected external change or write failure blocks leaving rather than overwriting silently.

    cargo test --locked -p stesura-core
    cargo test --locked --workspace
    xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo fmt --all -- --check

The smoke uses temporary synthetic data, not the development library. The GUI is not a full WYSIWYG editor yet. Its reversible plain-prose subset rejects unsupported Markdown rather than silently discarding it. The data format is not frozen. Full keyboard access, accessibility parity, user testing and Flatpak distribution are still gates.

## Code of conduct

The [GNOME Code of Conduct](https://conduct.gnome.org/) applies to this project: to its issues, its pull requests and every other place where it is discussed.

## Translations

User-visible text is translated with gettext. The catalogs are in `po/`: `stesura.pot` is the template, `it.po` and `en.po` the catalogs, `LINGUAS` the list of languages and `POTFILES.in` the sources and the desktop and AppStream templates that hold translatable text. Mark a string with `gettext`, `ngettext` (plurals) or `pgettext` (context).

To regenerate the template and merge it into every catalog (needs GNU gettext, `xgettext` and `msgmerge`):

    sh po/update-pot.sh

Then complete the new or fuzzy entries in `po/it.po` and `po/en.po`. To add a language, create its `.po` with `msginit` and list it in `po/LINGUAS`. Compiled `.mo` files are never committed: `data/install.sh` and the Flatpak build create them with `msgfmt`. `python3 tests/test_catalogs.py` checks the template, completeness and consistency of the catalogs and scans the sources for hardcoded text.

## Experimental Flatpak build

The development manifest targets GNOME 50 and its Rust SDK extension provisionally. CI fetches locked Cargo sources with `sh flatpak/prepare.sh`, resolves SDK dependencies, builds with `flatpak-builder --disable-download` and runs the synthetic smoke in an isolated runner installation. The build itself uses Cargo frozen/offline mode. A successful CI run uploads a development bundle and SHA-256 checksum, not a release. Do not install for real manuscript work. SDK compatibility, portal integration and user acceptance remain unverified.

### Test build for the owner checks

The bundle is a release-profile build for testing on real GNOME: development, not release. Its first start proposes a library in `Stesura`, in the documents of the author. Download, user-only install, the synthetic long-book fixture and uninstall are in [docs/testing/install-test-build.md](docs/testing/install-test-build.md). The owner-run checklist, whose result fields are empty until the owner fills them, is [docs/testing/owner-check-2.md](docs/testing/owner-check-2.md); it includes the rows of [docs/testing/owner-check-1.md](docs/testing/owner-check-1.md). It stays open after the build. What the build cannot do is in [docs/testing/known-limitations.md](docs/testing/known-limitations.md), and the licences of what it contains are in [data/licenses/README.md](data/licenses/README.md).

The bundle contains the optional modules, off until the author turns them on (Chapter Notes Pages and Poetry stay on in a library that was in use before they had a switch): today Alignment and Other Fonts, Chapter Notes Pages, Corkboard, Focus Mode, Footnotes, Goals and Sprints, LitRPG Boxes, More Exports, Page Views, Painted Covers, Pen Names and Bound Shelves, Poetry, Read Aloud and Look Up, Screenplay and Vim Keys (`--features alignment-fonts,cards,chapter-notes,covers,focus-mode,footnotes,goals,litrpg,more-exports,page-views,pen-names,poetry,read-aloud,screenplay,vim-keys`). A plain `cargo build` contains none. Painted Covers is the only module that uses the network, and only when the author asks for a cover; a build with it also needs libsoup 3 and libsecret (Fedora: libsoup3-devel libsecret-devel; Ubuntu: libsoup-3.0-dev libsecret-1-dev).
