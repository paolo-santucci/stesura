# Stesura

A native GNOME word processor for authors, designed to make writing a book feel as natural as writing on paper.

**Development branch: not ready for user testing or real manuscripts.** The first vertical slice supports a local library, new books, one continuous plain-prose chapter, native text editing and conservative autosave. The paginated editor and Typst experiments are retained separately in spikes/native-pagination. All NEO parity requirements remain in scope.

- [Product specification v0.4](docs/SPECIFICATION.md)
- [Technical memory](DEVELOPMENT.md)
- [Implementation plan and acceptance gates](docs/IMPLEMENTATION.md)
- [Rendering spike](spikes/native-pagination/RESULTS.md)

## Prebuilt development container (recommended)

The development image contains Ubuntu 24.04, the Rust toolchain from
`rust-toolchain.toml` (including rustfmt and Clippy), the locked application
crate cache, GTK 4, Libadwaita, Pango, Typst 0.13.1, PDF inspection tools,
Xvfb/D-Bus/xdotool, desktop/AppStream validation, Flatpak and Flatpak Builder,
GNOME Platform/SDK 50 and its Freedesktop 25.08 Rust SDK extension. It runs
as a non-root user and does not contain application source or manuscripts.

### Start developing

Install Docker (with the daemon running), Git and Visual Studio Code with
the **Dev Containers** extension, then:

    git clone https://github.com/paolo-santucci/stesura.git
    cd stesura
    git switch feature/application
    code .

Choose **Dev Containers: Reopen in Container** from the command palette.
The configuration pulls `ghcr.io/paolo-santucci/stesura-devcontainer:latest`;
it does not build the image or reinstall the system packages on each checkout.
Rust Analyzer and TOML editor support are configured for VS Code.

If the package is private, authenticate on the host first using a GitHub
classic personal access token with `read:packages`:

    docker login ghcr.io -u YOUR_GITHUB_USERNAME

Enter the token at the password prompt. The package owner can make the
container public in GitHub Packages settings after the first publication
to allow anonymous pulls. Do not commit credentials.

From the container terminal, run:

    cargo test --locked --no-default-features
    cargo test --locked
    xvfb-run -a dbus-run-session -- cargo run --locked -- --smoke
    cargo clippy --locked --all-targets -- -D warnings
    cargo fmt --all -- --check
    sh .devcontainer/verify.sh

The final command also verifies the installed toolchain, native packages,
Flatpak refs and desktop metadata. The published image is checked with
network access disabled. The Rust cache covers the application's committed
lockfile; new dependencies and the separate pagination spike may need
network access on their first build. Use the pinned toolchain with the
spike rather than assuming a second floating stable toolchain is installed.

For terminal-only development without VS Code:

    docker pull ghcr.io/paolo-santucci/stesura-devcontainer:latest
    docker run --rm -it --mount "type=bind,source=$PWD,target=/workspace" \
      -w /workspace ghcr.io/paolo-santucci/stesura-devcontainer:latest bash

On Linux, this example assumes the host user has UID/GID 1000; use the Dev
Containers UID adjustment or arrange workspace permissions for other IDs.
The image targets Linux amd64. Xvfb supports headless GUI tests, not visual
inspection of a real GNOME session. Run interactive Wayland, accessibility,
portal and Flatpak sandbox acceptance tests on a real Linux GNOME host or
the existing Flatpak CI: nested Flatpak sandbox execution depends on the
container host's namespace policy and is not enabled by privileged mode.
The installed Flatpak SDK refs are available for development; the existing
offline Flatpak packaging workflow remains authoritative.

### Update or rebuild the image

The [development container workflow](.github/workflows/devcontainer.yml)
builds and checks the image on environment-related pull requests, then
publishes only from trusted pushes to `feature/application` or `main`
and manual runs on those branches. Both branches share the development
`latest` tag; a successful build also publishes `sha-<full commit SHA>`.
These are development environment images, not application releases.
The registry login uses the workflow's scoped GITHUB_TOKEN.

To refresh locally, pull the image and run **Dev Containers: Rebuild
Container**. For a reproducible snapshot select the commit tag or registry
digest in the Dev Container configuration; the base OS package repositories
and Flatpak runtime branches themselves are not locked to exact revisions.

To build from source before the first publication, or to change the environment:

    docker build --platform linux/amd64 -f .devcontainer/Dockerfile \
      -t stesura-dev:local .
    docker run --rm --network none -v "$PWD:/workspace:ro" -w /workspace \
      -e CARGO_TARGET_DIR=/tmp/stesura-target stesura-dev:local \
      sh .devcontainer/verify.sh

For VS Code, temporarily set the Dev Container image to
`stesura-dev:local` after that local build. Do not commit this local override.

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
