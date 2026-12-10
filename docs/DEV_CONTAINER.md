# Stesura development container

The prebuilt development image is published to GitHub Container Registry (GHCR).
It provides the same environment whether you use Docker or Podman on Linux.
No local installation of Rust, GTK or the Flatpak SDK is needed.

- Image: `ghcr.io/paolo-santucci/stesura-devcontainer:latest`
- Architecture: Linux amd64 (x86-64).
- Base: Ubuntu 24.04; non-root developer account `vscode`.
- Tools: the Rust toolchain from [rust-toolchain.toml](../rust-toolchain.toml),
  rustfmt, Clippy, locked application crate cache, GTK 4, Libadwaita, Pango,
  Typst 0.13.1, PDF inspection, Xvfb/D-Bus/xdotool, desktop/AppStream validation,
  Flatpak Builder, GNOME Platform/SDK 50 and Freedesktop 25.08 Rust SDK extension.
- Developer CLI tools: Vim (`vim`), GitHub CLI (`gh`), Git (`git`),
  Git Filter Repo (`git filter-repo`) and ripgrep (`rg`). The verification
  script checks all five commands offline before the image is published.

The image contains no application source or manuscripts. The checkout is mounted
from the host. This is a development environment, not a Stesura release.
Use synthetic data only.

## 1. Prepare the host

Install Git and either Docker (with the daemon running and accessible to your
user) or Podman. For Fedora, for example:

```sh
sudo dnf install git podman
podman info
```

For Podman, use a modern rootless installation, configured with subordinate
UID/GID ranges. Run Podman as your ordinary host user, not with sudo.
See [Podman rootless documentation](https://github.com/containers/podman/blob/main/docs/tutorials/rootless_tutorial.md).

Clone the repository if you have not already done so:

```sh
git clone https://github.com/paolo-santucci/stesura.git
cd stesura
git switch feature/application
```

Run the following host commands from the repository root.

### Registry authentication (only if required)

If GHCR denies access because the package is private, authenticate using a
GitHub classic personal access token with `read:packages` and access to the
package. Enter the token at the password prompt.

Docker:

```sh
docker login ghcr.io -u YOUR_GITHUB_USERNAME
```

Podman (persistent user authentication on Linux):

```sh
mkdir -p "$HOME/.config/containers"
podman login --authfile "$HOME/.config/containers/auth.json" ghcr.io -u YOUR_GITHUB_USERNAME
```

When a later Podman command or the IDE needs those credentials, set:

```sh
export REGISTRY_AUTH_FILE="$HOME/.config/containers/auth.json"
```

Launch VS Code from the same environment if it needs this setting.
The package owner may make the package public in GitHub Packages settings
to allow anonymous pulls. Never commit tokens or authentication files.

## 2. Docker

### VS Code Dev Containers

Install Visual Studio Code and the **Dev Containers** extension, then run:

```sh
docker pull ghcr.io/paolo-santucci/stesura-devcontainer:latest
code .
```

Choose **Dev Containers: Reopen in Container** from the command palette.
[devcontainer.json](../.devcontainer/devcontainer.json) selects the prebuilt
image and the non-root user and configures Rust Analyzer, Clippy and TOML
editor support. It does not rebuild the image or reinstall system packages.

### Terminal only

```sh
docker pull ghcr.io/paolo-santucci/stesura-devcontainer:latest
docker run --rm -it --init \
  --mount "type=bind,source=$PWD,target=/workspace" \
  -w /workspace ghcr.io/paolo-santucci/stesura-devcontainer:latest bash
```

This Linux example assumes that the host user has UID/GID 1000, matching the
image's developer account. On other IDs use the Dev Containers UID adjustment
or arrange appropriate workspace permissions. Do not recursively change
ownership of your host checkout just to make the container work.

## 3. Podman (rootless)

### Terminal only

Pull the same image, then map your host account to the image's existing
developer UID/GID. Determine the IDs from the image rather than assuming
that your host IDs match.

```sh
IMAGE=ghcr.io/paolo-santucci/stesura-devcontainer:latest
podman pull "$IMAGE"
DEV_UID=$(podman run --rm "$IMAGE" id -u)
DEV_GID=$(podman run --rm "$IMAGE" id -g)

podman run --rm -it --init \
  --userns="keep-id:uid=$DEV_UID,gid=$DEV_GID" --user vscode \
  -v "$PWD:/workspace:Z" -w /workspace "$IMAGE" bash
```

The `keep-id` mapping makes the files created in the mounted checkout belong
to your host account while retaining the image's non-root developer account
and its preinstalled Rust/Flatpak files. The `:Z` suffix applies a private
SELinux container label to the checkout, which is useful on Fedora. Use it
only on the dedicated project directory, never on your entire home directory.
Use `:z` instead if multiple containers must share the same checkout.

The container is removed when you exit, but changes to the mounted repository
(including Cargo's default target directory) remain on the host. Changes made
only to the container's filesystem do not persist across removal.

### VS Code with Podman

Install the **Dev Containers** extension and set **Dev Containers: Docker
Path** to `podman` in your local VS Code user settings:

```json
{
  "dev.containers.dockerPath": "podman"
}
```

For rootless Podman on SELinux hosts, use the explicit attach procedure below
so the workspace mount and user namespace are controlled by Podman. This also
avoids altering the shared Docker-oriented devcontainer.json.

From the host, with the repository as your working directory:

```sh
IMAGE=ghcr.io/paolo-santucci/stesura-devcontainer:latest
podman pull "$IMAGE"
DEV_UID=$(podman run --rm "$IMAGE" id -u)
DEV_GID=$(podman run --rm "$IMAGE" id -g)

podman run -d --name stesura-dev --init \
  --userns="keep-id:uid=$DEV_UID,gid=$DEV_GID" --user vscode \
  -v "$PWD:/workspace:Z" -w /workspace "$IMAGE" sleep infinity
code .
```

In VS Code:

1. Choose **Dev Containers: Attach to Running Container...**.
2. Select `stesura-dev` and open the `/workspace` folder.
3. Install Rust Analyzer and Even Better TOML in the attached container.
   Set `rust-analyzer.check.command` to `clippy` if desired.

Attaching to an existing container does not automatically apply all project
Dev Container customizations. For subsequent sessions, start the named
container with `podman start stesura-dev` if it is stopped and attach again.
For a terminal in the same container:

```sh
podman exec -it stesura-dev bash
```

Stop the named container with `podman stop stesura-dev`. After closing VS Code,
remove it with `podman rm stesura-dev` when you need to recreate it.
Neither operation deletes the mounted checkout.

Podman support is documented against the official
[Podman run reference](https://docs.podman.io/en/latest/markdown/podman-run.1.html)
and [VS Code container engine guidance](https://code.visualstudio.com/remote/advancedcontainers/docker-options).
The explicit attach procedure is not a claim that every Dev Containers
feature is compatible with every Podman version.

## 4. Build and verify Stesura

From the repository root **inside** either container:

```sh
cargo test --locked --no-default-features
cargo test --locked
xvfb-run -a dbus-run-session -- cargo run --locked -- --smoke
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all -- --check
sh .devcontainer/verify.sh
```

The final command checks the installed toolchain, native packages, Flatpak
refs, desktop metadata and the application's offline Rust quality gates.
The image's crate cache covers the application's committed lockfile; newly
added dependencies and the separate pagination spike may require network
access on the first build. Use the pinned toolchain for the spike rather
than assuming a second floating stable toolchain is installed.

For a separate offline check of the image from the host (read-only checkout,
temporary target directory):

Docker:

```sh
docker run --rm --network none \
  -v "$PWD:/workspace:ro" -w /workspace \
  -e CARGO_TARGET_DIR=/tmp/stesura-target \
  ghcr.io/paolo-santucci/stesura-devcontainer:latest sh .devcontainer/verify.sh
```

Podman (with IMAGE, DEV_UID and DEV_GID set as above):

```sh
podman run --rm --network none \
  --userns="keep-id:uid=$DEV_UID,gid=$DEV_GID" --user vscode \
  -v "$PWD:/workspace:ro,Z" -w /workspace \
  -e CARGO_TARGET_DIR=/tmp/stesura-target \
  "$IMAGE" sh .devcontainer/verify.sh
```

Do not run the private-label example concurrently with another container
using the same checkout; use a shared SELinux label or a separate checkout.

### GUI and Flatpak limitations

Xvfb supports headless GUI tests, not visual inspection of a real GNOME
session. Interactive Wayland, accessibility, portal and Flatpak sandbox
acceptance require a real Linux GNOME host or the existing applicable CI.
Nested Flatpak sandbox execution depends on the container host's namespace
policy. Do not use privileged mode or disable SELinux as a workaround.
The installed Flatpak SDK refs are available for development; the existing
[Flatpak packaging workflow](../.github/workflows/flatpak.yml) remains
authoritative for offline builds and sandbox smoke tests.

## 5. Update or rebuild the image

The [development container workflow](../.github/workflows/devcontainer.yml)
builds and checks the image on environment-related pull requests, then
publishes only from trusted pushes to `feature/application` or `main`
and manual runs on those branches. Both branches share the development
`latest` tag; a successful build also publishes `sha-<full commit SHA>`.
The registry login uses the workflow's scoped GITHUB_TOKEN.

To refresh Docker, pull the image again and choose **Dev Containers:
Rebuild Container**. For Podman, pull again, remove the stopped named
container and recreate it using the commands in section 3.
A running container does not switch images automatically.

To select a specific snapshot, use the commit tag or registry digest instead
of `latest` in the CLI commands or Dev Container configuration. OS package
repositories and Flatpak runtime branches themselves are not locked to
exact revisions.

To build locally instead of pulling from GHCR:

```sh
docker build --platform linux/amd64 -f .devcontainer/Dockerfile \
  -t stesura-dev:local .
```

Or with rootless Podman:

```sh
podman build --platform linux/amd64 -f .devcontainer/Dockerfile \
  -t stesura-dev:local .
```

Substitute the local image name in the corresponding run commands above,
including the UID/GID discovery for Podman, and skip the registry pull.
For VS Code with Docker, temporarily set the Dev Container image to
`stesura-dev:local`. Do not commit this local override.
Rootless image builds are host-dependent, particularly during Flatpak SDK
installation; GHCR is the recommended source of the prebuilt image.

## References

- [VS Code Dev Containers](https://code.visualstudio.com/docs/devcontainers/containers)
- [VS Code: attach to a running container](https://code.visualstudio.com/docs/devcontainers/attach-container)
- [Podman documentation](https://docs.podman.io/)
- [GitHub Container Registry](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry)
