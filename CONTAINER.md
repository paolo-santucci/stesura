# Development container

One image has everything needed to build, test and package Stesura on Linux:
the Rust toolchain `rust-toolchain.toml` pins, GTK 4, libadwaita and Pango,
Typst, Pandoc, the desktop and AppStream validators, Xvfb, D-Bus and the AT-SPI
accessibility bus for headless runs, flatpak-builder with the GNOME 50 runtimes, and the command-line tools.
Your personal state (git identity, GitHub login, crate cache) lives in your
home directory, not in the image, and a bootstrap script sets it up.

The image is published as **`ghcr.io/paolo-santucci/stesura`**, built from
[`container/Containerfile`](container/Containerfile) following the
[common container rules](container/common/RULES.md). It contains no
application source or manuscripts: the checkout comes from your machine or is
cloned into your home. It is a development environment, not a Stesura
release. Use synthetic data only.

- [What is in the image](#what-is-in-the-image)
- [Get the image](#get-the-image)
- [Use it with airtight-box](#use-it-with-airtight-box) (recommended for agents)
- [Use it with Podman](#use-it-with-podman)
- [Use it with Docker](#use-it-with-docker)
- [Cloud](#cloud) (Claude Code on the web)
- [Bootstrap](#bootstrap)
- [Smoke tests](#smoke-tests)
- [Daily work](#daily-work)
- [GUI, accessibility and Flatpak](#gui-accessibility-and-flatpak)
- [Build the image locally](#build-the-image-locally)
- [How CI builds and publishes the image](#how-ci-builds-and-publishes-the-image)
- [What the image does not contain](#what-the-image-does-not-contain)
- [Troubleshooting](#troubleshooting)
- [Changes: common container parts](#changes-common-container-parts)
- [Changes from the old dev container](#changes-from-the-old-dev-container)

## What is in the image

| Component | Details |
| --- | --- |
| Base | Ubuntu 26.04 (as the `application.yml` runner), `linux/amd64` |
| Rust | The channel in `rust-toolchain.toml`, with rustfmt and Clippy, through rustup in `/opt/rustup` (proxies in `/opt/cargo/bin`). `CARGO_HOME` stays `~/.cargo`, so the crate cache and `cargo install` belong to you |
| GNOME | GTK 4 (≥ 4.22) and libadwaita (≥ 1.9), the GNOME 50 floor, Pango, libsoup 3 and libsecret development files, `gdb` |
| Translation | `gettext` (`msgfmt`, `xgettext`, `msgmerge`) for the catalogs |
| Publication | Typst 0.13.1 (checksum-verified), `poppler-utils` (`pdfinfo`, `pdftotext`) |
| Book format | Pandoc 3.15 (checksum-verified), the version of the manual in `docs/references/pandoc/`, to check Markdown samples |
| Checks | `desktop-file-validate`, `appstreamcli`, `python3` for the contract tests |
| Headless | Xvfb (`xvfb-run`), D-Bus (`dbus-run-session`), `xdotool`, `wayland-info`, DejaVu and Liberation fonts |
| Accessibility | The AT-SPI accessibility bus (`at-spi2-core`), which a private session D-Bus starts on demand, and `pyatspi` (`python3-pyatspi`) to read GTK's accessibility tree |
| Flatpak | `flatpak`, `flatpak-builder`, and system-wide `org.gnome.Platform//50`, `org.gnome.Sdk//50`, `org.freedesktop.Sdk.Extension.rust-stable//25.08` (read from the Flatpak manifest) |
| Tools | `git`, `git-filter-repo`, `gh` (from GitHub's apt repository), `vim`, `ripgrep` (`rg`), `just`, `shellcheck`, `jq`, `curl`, `openssh-client`, `bash-completion` |
| Seed | A crate cache for `Cargo.lock` (`/opt/cargo-seed`); the bootstrap copies it into `~/.cargo`, so builds and tests work offline |
| User | `dev`, uid/gid 1000, **no sudo** |
| Helpers | `stesura-bootstrap`, `stesura-smoke-test` |

Environment: `RUSTUP_HOME` is set and `PATH` has the rustup proxies.
`/etc/profile.d/10-stesura.sh`, read by login shells and by interactive bash,
adds `~/.cargo/bin` and restores the rest for shells that do not inherit the
image environment (`su -`, SSH, some terminal integrations).

## Get the image

```bash
podman pull ghcr.io/paolo-santucci/stesura:latest
```

Tags: `latest` (the last build of `main`),
`sha-<commit>` (every published build) and `YYYYMMDD` (weekly rebuild). OS
packages and Flatpak branches are not locked to exact revisions: for an exact
snapshot use the digest. If the pull is denied, the package is private: log
in with a token that has `read:packages`:

```bash
read -rsp 'GHCR read token: ' GHCR_TOKEN; echo
printf '%s' "$GHCR_TOKEN" | podman login ghcr.io -u YOUR_GITHUB_LOGIN --password-stdin
unset GHCR_TOKEN
```

To build the image yourself, see [Build the image locally](#build-the-image-locally).

## Use it with airtight-box

[airtight-box](https://github.com/paolo-santucci/airtight-box) runs the image
as a persistent rootless Podman container with its own home, no access to
your real home, and SELinux enforcing. It is the recommended way to let coding
agents work on Stesura.

```bash
airtight-box stesura --image ghcr.io/paolo-santucci/stesura:latest \
    --home-mode shared --gpu auto --gui wayland \
    --pids 4096 --memory 8g

airtight-box --enter stesura
stesura-bootstrap --clone        # clones main into ~/stesura, then sets up
cd ~/stesura
cargo test --locked --workspace
cargo run --locked -p stesura    # opens Stesura on your desktop
```

- **Home:** `/home/stesura` inside the container, `~/airtight-home/stesura`
  on the host. With `--home-mode shared` you can open the checkout from the
  host as your own files. The image's `dev` account is renamed after the box
  (`stesura`), like its home.
- **GUI:** `--gui wayland` lets Stesura open its window on your desktop. It
  needs the airtight-box SELinux domain, installed once (see the airtight-box
  README). Without it, use `--gui none` and run headless.
- **Root:** there is no sudo. Run administrative commands from the host with
  `airtight-box --root-run stesura COMMAND` (create the box with `--packages`
  if you need `apt-get`).
- **Updating the image:** pull the new image, remove the container and create
  it again with the same command. The home is kept; run `stesura-bootstrap`
  again, it only changes what is missing.

## Use it with Podman

Rootless Podman, with your checkout on the host mounted into the container:

```bash
cd ~/src/stesura                         # your checkout on the host
podman run -d --name stesura \
    --userns=keep-id:uid=1000,gid=1000 \
    -v "$PWD":/workspace:Z \
    -v stesura-home:/home/dev \
    --memory 8g --pids-limit 4096 \
    ghcr.io/paolo-santucci/stesura:latest sleep infinity

podman exec -it stesura bash -l
stesura-bootstrap
```

What each option does:

| Option | Why |
| --- | --- |
| `--userns=keep-id:uid=1000,gid=1000` | Maps your host user onto `dev`, whatever your host uid, so the checkout is writable and new files belong to you |
| `-v "$PWD":/workspace:Z` | The checkout. `:Z` gives it a private SELinux label for this container, so SELinux stays on (do not use `--security-opt label=disable`). Use `:Z` only on your own project directories, never on your home, and do not share one checkout between two containers labelled this way |
| `-v stesura-home:/home/dev` | A named volume for the home: crate cache, git configuration and GitHub login survive a new container |
| `--memory`, `--pids-limit` | Compiling GTK crates needs room; the pids limit counts threads |

For GPU rendering add `--device /dev/dri`. For a one-off shell instead of a
long-running container:

```bash
podman run -it --rm --userns=keep-id:uid=1000,gid=1000 \
    -v "$PWD":/workspace:Z -v stesura-home:/home/dev \
    ghcr.io/paolo-santucci/stesura:latest
```

To check the image and the checkout fully offline, as CI does:

```bash
podman run --rm --network none -e CARGO_NET_OFFLINE=true \
    --userns=keep-id:uid=1000,gid=1000 \
    -v "$PWD":/workspace:Z -v stesura-home:/home/dev \
    ghcr.io/paolo-santucci/stesura:latest stesura-smoke-test --full
```

Root commands: `podman exec --user root stesura apt-get install -y PACKAGE`.
Changes made this way stay in that container only; add lasting packages to
the Containerfile.

## Use it with Docker

The image works with Docker as well, on Linux:

```bash
docker run -it --rm -v "$PWD":/workspace -v stesura-home:/home/dev \
    ghcr.io/paolo-santucci/stesura:latest
```

The development user is uid 1000: the checkout must be writable by uid 1000
(or pass `--user "$(id -u):$(id -g)"`).

## Cloud

For a Claude Code cloud session (or a similar disposable VM): the session runs
as root on the VM, Docker is available, and outbound HTTPS goes through a
session proxy with its own CA. Run this block from the repository root on the
VM. It is safe to run again: it replaces the container and keeps the home
volume.

```bash
if ! docker info >/dev/null 2>&1; then
    nohup dockerd >/tmp/dockerd.log 2>&1 &
    timeout 60 sh -c 'until docker info >/dev/null 2>&1; do sleep 1; done'
fi
docker image inspect ghcr.io/paolo-santucci/stesura:latest >/dev/null 2>&1 \
    || docker pull ghcr.io/paolo-santucci/stesura:latest

# dev is uid 1000: give it the checkout, and let root's git keep reading it.
chown -R 1000:1000 "$PWD"
git config --global --get-all safe.directory | grep -qxF "$PWD" \
    || git config --global --add safe.directory "$PWD"

docker rm -f stesura >/dev/null 2>&1 || true
docker run -d --name stesura --network host \
    -v "$PWD":/workspace -v stesura-home:/home/dev \
    -v "$HOME/.ccr/ca-bundle.crt":/etc/ssl/certs/session-ca.crt:ro \
    -e HTTPS_PROXY -e https_proxy -e NO_PROXY -e no_proxy \
    -e SSL_CERT_FILE=/etc/ssl/certs/session-ca.crt \
    -e CURL_CA_BUNDLE=/etc/ssl/certs/session-ca.crt \
    -e GIT_SSL_CAINFO=/etc/ssl/certs/session-ca.crt \
    -e CARGO_HTTP_CAINFO=/etc/ssl/certs/session-ca.crt \
    --memory 12g --pids-limit 4096 \
    ghcr.io/paolo-santucci/stesura:latest sleep infinity

docker exec stesura bash -lc 'stesura-bootstrap --non-interactive --skip-smoke-test'
```

Then run every build, test and check inside the container:

```bash
docker exec stesura bash -lc 'cargo test --locked -p stesura-core'
docker exec stesura bash -lc 'stesura-smoke-test --full'
```

- **Docker:** a VM that was suspended comes back with Docker stopped. The block
  starts `dockerd` directly, because `service docker start` fails there
  (`ulimit: error setting limit`). Its log is `/tmp/dockerd.log`.
- **Network:** the session proxy listens on the VM's loopback address, so the
  container needs `--network host` to reach it. The proxy address and the CA
  belong to the session: if they change, run the block again. Where there is no
  session proxy, leave out `--network host`, the CA mount and the `-e` options.
- **Git and GitHub:** the bootstrap reports the git identity and the GitHub
  login as still to do. Leave them so: commit, push and use `gh` on the VM,
  outside the container, and pass no token to it.
- **Ownership:** files that root creates or replaces on the VM belong to root.
  Run the `chown` line again before a command in the container has to change
  them (for example `cargo fmt --all`).
- **Time:** on a 4-CPU, 15 GB VM with the image already present, the bootstrap
  took 2 s and the first `stesura-smoke-test --full` about 5 min, nearly all
  of it compiling; a second run took about 2 min 30 s with `target/` already built. Give the command a
  timeout of 10 minutes, or run it in the background.
- **Expected warnings:** no GitHub login, no display, no GPU and no session
  D-Bus. They do not fail the smoke test.

## Bootstrap

`stesura-bootstrap` sets up what an image cannot carry, because it is
personal or belongs to one checkout. It never needs root and every step
checks before it changes anything, so you can run it again at any time.

| Step | What it does |
| --- | --- |
| git identity | Asks for `user.name` and `user.email` if they are missing; sets `init.defaultBranch=main` and `core.editor=vim` only when unset |
| GitHub CLI | Uses `GH_TOKEN`/`GITHUB_TOKEN` if set, otherwise runs `gh auth login` and `gh auth setup-git` |
| Checkout | Finds the checkout (current directory, `/workspace`, `~/stesura`) or clones `main` with `--clone[=DIR]` |
| safe.directory | Marks the checkout safe only if git refuses it (owned by another uid) |
| Rust toolchain | Installs the channel the checkout's `rust-toolchain.toml` pins if the image does not have it (it then lives in that container only: pull a newer image) |
| Crate cache | Copies the image's seed into `~/.cargo`, then `cargo fetch --locked` for whatever the checkout's `Cargo.lock` still needs |
| Smoke test | Runs `stesura-smoke-test` at the level you choose |

```text
stesura-bootstrap [options]
  --non-interactive    never prompt; steps that need input are reported instead
  --interactive        prompt even when stdin does not look like a terminal
  --repo DIR           the checkout
  --clone[=DIR]        clone the repository into DIR (default ~/stesura),
                       branch main
  --skip-project-setup skip Stesura's steps (the pinned toolchain, the crate
                       cache)
  --skip-smoke-test    do not run the smoke test at the end
  --smoke-level LEVEL  image | project | full  (default: image)
```

`STESURA_REPO_URL` and `STESURA_REPO_BRANCH` override the clone source. The
script ends with a summary of what is still to do by hand and exits with
status 1 if anything failed.

## Smoke tests

`stesura-smoke-test` checks that the environment is healthy. It runs every
check and reports all problems at once; warnings do not fail the run.

| Level | Checks |
| --- | --- |
| *(default)* image | Non-root user, writable home, image environment, UTF-8 locale. `git`, `gh`, `git-filter-repo`, `vim`, `rg`, `just`, `curl`, `jq`, `shellcheck`, `python3`, `cargo`, `rustc`, `gcc`, `gdb`, `pkg-config`, `typst`, `pandoc`, `pdfinfo`, `xdotool`, `msgfmt`, `xgettext`, `msgmerge`, `desktop-file-validate`, `appstreamcli`, `flatpak`, `flatpak-builder`, `xvfb-run`, `dbus-run-session`, each one found and the main ones exercised (commit, history rewrite, search, headless edit, a recipe, lint). `rustc` is the pinned toolchain, rustfmt and Clippy are installed, `cargo` builds and runs a crate offline. GTK ≥ 4.22, libadwaita ≥ 1.9, Pango, PangoCairo, libsoup 3 and libsecret are found and `cc` compiles and links a libadwaita program. Typst compiles a document and `pdfinfo` reads the PDF. Pandoc converts a sample with a rule, an identifier, emphasis and underline. Xvfb and a private D-Bus start. A GTK 4 window run under them is read back through the accessibility bus (`pyatspi` finds its button by role and name). The three Flatpak refs are installed. The crate seed and its copy in your home. Host: display, GPU render node, session bus (warnings when missing) |
| `--project` | Also: the checkout is readable by git and writable, its pinned toolchain is installed (and matches the image), `Cargo.lock` is committed and resolves offline, `tests/test_packaging.py` and `tests/test_flatpak.py` pass, the desktop file and the AppStream metadata validate, the workspace has exactly the `stesura` and `stesura-core` packages, `cargo test --locked -p stesura-core` (core tests) passes |
| `--full` | Also what `application.yml` runs: `cargo test --locked --workspace`, the headless smoke run (`xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke`), `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` |

```bash
stesura-smoke-test              # the image, offline, in under a minute
stesura-smoke-test --project    # plus the contract and core tests
stesura-smoke-test --full       # plus the application gates
```

## Daily work

The repository is a Cargo workspace: the application package `stesura` at the
root and the GTK-free `stesura-core` in `crates/stesura-core`.

The gates of `AGENTS.md` section 5 run unchanged inside the container, from
the repository root:

```sh
cargo test --locked -p stesura-core
cargo test --locked --workspace
xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 tests/test_packaging.py
desktop-file-validate data/io.github.paolo_santucci.Stesura.desktop
appstreamcli validate --no-net data/io.github.paolo_santucci.Stesura.metainfo.xml
python3 tests/test_flatpak.py
```

`stesura-smoke-test --full` runs the same set. The seeded crate cache covers
the committed `Cargo.lock`; new dependencies and the separate pagination
spike may need the network on their first build.

## GUI, accessibility and Flatpak

Xvfb supports headless GUI tests, not visual inspection of a real GNOME
session. With airtight-box `--gui wayland`, `cargo run` opens Stesura on your
desktop with SELinux still enforcing; plain Podman cannot connect to the
session socket while SELinux is on, and privileged mode or disabled SELinux
are not acceptable workarounds.

GTK publishes its accessibility tree on the AT-SPI accessibility bus. The
container has no session D-Bus of its own (it does not share your desktop's,
which would expose your desktop services to the box), so run the application
or a test under `dbus-run-session`: the private bus starts the accessibility
bus when GTK asks for it, and `pyatspi` reads the tree from there.

```sh
xvfb-run -a dbus-run-session -- sh -c '
    cargo run --locked -p stesura & app=$!
    python3 my_accessibility_check.py   # pyatspi: names, roles, focus order
    kill "$app"'
```

Without a session D-Bus GTK cannot reach the accessibility bus: it warns
`Couldn't connect to accessibility bus` or aborts. This checks names, roles,
states and focus order automatically; it is not Orca acceptance.

Interactive Wayland, screen reader (Orca), portal and Flatpak sandbox
acceptance require a real GNOME host or the applicable CI. Nested Flatpak
sandboxes depend on the host's namespace policy and usually do not run in a
rootless container. The installed Flatpak refs are there for development and
inspection; [`flatpak.yml`](.github/workflows/flatpak.yml) remains
authoritative for the offline build and the sandbox smoke test.

## Build the image locally

The build context is the repository root, and the common parts come from the
`container/common` submodule:

```bash
git submodule update --init
podman build -f container/Containerfile -t stesura .
```

Then use `localhost/stesura` instead of `ghcr.io/paolo-santucci/stesura:latest`
in the commands above. Build arguments:

| Argument | Default |
| --- | --- |
| `TYPST_VERSION` / `TYPST_SHA256` | `0.13.1` and its checksum |
| `PANDOC_VERSION` / `PANDOC_SHA256` | `3.15` and its checksum; keep the version equal to `docs/references/pandoc/SOURCE.md` |

The Rust channel comes from `rust-toolchain.toml` and the Flatpak refs from
the manifest, so the image follows the repository. Only `Cargo.toml`,
`crates/stesura-core/Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, the Flatpak manifest, the files in
`container/` and the common parts are sent to the build (`.dockerignore`, which Podman
reads too). Installing the Flatpak SDK makes the build large and slow;
pulling from GHCR is quicker.

## How CI builds and publishes the image

`.github/workflows/container.yml`:

| Trigger | Builds and tests | Publishes |
| --- | --- | --- |
| Push to `main` touching `container/**`, `.dockerignore`, `.gitmodules`, `Cargo.toml`, `crates/**/Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, the Flatpak manifest or the workflow | yes | `latest`, `sha-<commit>` |
| Pull request touching the same paths | yes | no |
| Weekly schedule (Monday 06:17 UTC, from `main`): Ubuntu security fixes, new `gh` releases, Flatpak updates | yes | `latest`, `sha-<commit>`, `YYYYMMDD` |
| Manual run on `main` | yes | yes |
| Manual run on another branch | yes | no |

Every run lints the scripts in `container/` with shellcheck (following the
common frameworks), executes the
image smoke test without network, runs the bootstrap (with network) into a
home volume, then the `--full` smoke test **with the network disabled**: the
contract, core and workspace tests, the headless smoke run, Clippy and
rustfmt. Nothing is published unless every step passes. Registry login uses
the workflow's scoped `GITHUB_TOKEN`.

Dependabot (`.github/dependabot.yml`) opens a pull request against
`main` when `container/common` changes; the same workflow tests it.

## What the image does not contain

- **Application source, manuscripts and personal data:** only manifests and
  the container scripts enter the build.
- **Anything personal:** git identity, GitHub login, tokens and caches are
  created in your home by the bootstrap.
- **sudo:** the development user cannot become root. Root work goes through
  the host (`podman exec --user root`, `airtight-box --root-run`), so an agent
  working as the development user cannot either.

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| `denied` / `unauthorized` pulling the image | Log in to `ghcr.io` with a `read:packages` token (see [Get the image](#get-the-image)) |
| `Permission denied` on `/workspace` | Rootless Podman: use `--userns=keep-id:uid=1000,gid=1000` and mount with `:Z` |
| `git` refuses the checkout (`dubious ownership`) | Run `stesura-bootstrap` (marks it safe) |
| `the checkout pins Rust X, which is not installed` | Run `stesura-bootstrap` (installs it), and pull a newer image to keep it |
| The first build downloads every crate | Run `stesura-bootstrap`, which copies the seeded crate cache into `~/.cargo` |
| `cargo` fails offline on a new dependency | Run `cargo fetch --locked` once with the network |
| `AT-SPI: Couldn't connect to accessibility bus` (GTK warns or aborts) | No session D-Bus in this shell: run the program under `dbus-run-session` (see [GUI, accessibility and Flatpak](#gui-accessibility-and-flatpak)). An image without `at-spi2-core` says `org.a11y.Bus was not provided by any .service files`: pull a newer image |
| `Wayland display reachable` fails | airtight-box: `airtight-box --gui-status stesura`; after a new login, `airtight-box --restart stesura` |
| `flatpak-builder` fails with bubblewrap or namespace errors | Nested sandboxes are not available in the container; use `flatpak.yml` or a real host |
| `this shell lacked RUSTUP_HOME ...` | You entered without the image environment; open a login shell (`bash -l`) |
| `podman build` fails on `container/common/...` | The submodule is not checked out: `git submodule update --init` |

## Changes: common container parts

The scripts are now built on
[common-container](https://github.com/paolo-santucci/common-container),
included as the `container/common` submodule: the common packages (now with
`just`), the user, the profile installation, the bootstrap and smoke-test
frameworks and the Rust stack are shared by every project.

- The image records its Rust toolchain in `/opt/rustup/cc-toolchain`
  (it was `/opt/rustup/stesura-toolchain`).
- The bootstrap no longer reports the display, the GPU and the session bus:
  the smoke test does, as warnings.
- The `USERNAME`, `USER_UID` and `USER_GID` build arguments are gone: the
  user is always `dev`, uid/gid 1000.

## Changes from the old dev container

The VS Code dev container configuration (`.devcontainer/`, its
`verify.sh`, `docs/DEV_CONTAINER.md` and `.github/workflows/devcontainer.yml`)
was replaced by this setup:

- The image is now `ghcr.io/paolo-santucci/stesura`;
  `stesura-devcontainer` is no longer updated.
- The user is `dev` instead of `vscode`, without sudo, and the checkout is
  mounted at `/workspace`.
- Rust lives in `/opt/rustup` instead of `/home/vscode/.rustup`, and the
  Flatpak runtimes are installed system-wide instead of in the user's home,
  so both survive a home volume. The crate cache moved from the image's
  `CARGO_HOME` to a seed the bootstrap copies into `~/.cargo`.
- `CARGO_BUILD_JOBS=2` and `CARGO_PROFILE_DEV_DEBUG=0` are no longer set in
  the image: they were CI constraints. `application.yml` keeps the second one.
- `stesura-smoke-test --full` replaces `.devcontainer/verify.sh`, and
  `stesura-bootstrap` is new. CI still runs the full gates offline.
- Typst is now checksum-verified, and `gh` comes from GitHub's apt repository.
- The Podman instructions keep SELinux on (`:Z`) instead of disabling labels.
