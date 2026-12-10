# Stesura

A native GNOME word processor for authors, designed to make writing a book feel as natural as writing on paper.

**Development branch: not ready for user testing or real manuscripts.** The first vertical slice supports a local library, new books, one continuous plain-prose chapter, native text editing and conservative autosave. The paginated editor and Typst experiments are retained separately in spikes/native-pagination. All NEO parity requirements remain in scope.

- [Product specification v0.4](docs/SPECIFICATION.md)
- [Technical memory](DEVELOPMENT.md)
- [Implementation plan and acceptance gates](docs/IMPLEMENTATION.md)
- [Rendering spike](spikes/native-pagination/RESULTS.md)

## Prebuilt development container (recommended)

Develop with the prebuilt GHCR image using Docker or rootless Podman, with VS Code or a terminal. See the [development container guide](docs/DEV_CONTAINER.md) for setup, registry authentication, tests, updates and local builds.

## Developer build (Linux only)

Rust stable, GTK 4 >= 4.8, libadwaita, pkg-config and a C linker. On Fedora: gcc gtk4-devel libadwaita-devel pkgconf-pkg-config. On Ubuntu: build-essential libgtk-4-dev libadwaita-1-dev pkg-config.

    CARGO_PROFILE_DEV_DEBUG=0 cargo run -j 1

Development data: XDG data directory / stesura-development / library. Do not open or store a real manuscript in this experimental build. Enter a book title, press Enter, write and return to the library using the bottom button or Alt+Left. Changes save after a pause and before returning/closing. A detected external change or write failure blocks leaving rather than overwriting silently.

    cargo test --no-default-features
    cargo test
    xvfb-run -a dbus-run-session -- cargo run -- --smoke

The smoke uses temporary synthetic data, not the development library. The GUI is not a full WYSIWYG editor yet. Its reversible plain-prose subset rejects unsupported Markdown rather than silently discarding it. The data format is not frozen. Full keyboard access, accessibility parity, user testing and Flatpak distribution are still gates.

## Experimental Flatpak build

The development manifest targets GNOME 50 and its Rust SDK extension provisionally. CI fetches locked Cargo sources with `sh flatpak/prepare.sh`, resolves SDK dependencies, builds with `flatpak-builder --disable-download` and runs the synthetic smoke in an isolated runner installation. The build itself uses Cargo frozen/offline mode. A successful CI run uploads a development bundle and SHA-256 checksum, not a release. Do not install for real manuscript work. SDK compatibility, portal integration and user acceptance remain unverified.
