FROM ubuntu:24.04

LABEL org.opencontainers.image.source="https://github.com/paolo-santucci/stesura" \
      org.opencontainers.image.description="Stesura GNOME development environment (not an application release)" \
      org.opencontainers.image.licenses="GPL-3.0-only"

ENV LANG=C.UTF-8 LC_ALL=C.UTF-8
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    appstream build-essential ca-certificates curl dbus dbus-x11 desktop-file-utils \
    flatpak flatpak-builder fonts-dejavu-core fonts-liberation gdb gh git git-filter-repo \
    libadwaita-1-dev libgtk-4-dev libpango1.0-dev pkg-config poppler-utils \
    python3 ripgrep sudo vim xauth xdotool xvfb xz-utils \
    && rm -rf /var/lib/apt/lists/* \
    && if id ubuntu >/dev/null 2>&1; then userdel --remove ubuntu; fi \
    && useradd --create-home --user-group --shell /bin/bash --uid 1000 vscode \
    && install -d -o vscode -g vscode /tmp/stesura-deps \
    && dbus-uuidgen --ensure

# Typst version used by the existing publication spike CI.
ARG TYPST_VERSION=0.13.1
RUN curl --fail --silent --show-error --location --retry 3 \
    "https://github.com/typst/typst/releases/download/v${TYPST_VERSION}/typst-x86_64-unknown-linux-musl.tar.xz" \
    -o /tmp/typst.tar.xz \
    && tar -xJf /tmp/typst.tar.xz -C /tmp \
    && install "/tmp/typst-x86_64-unknown-linux-musl/typst" /usr/local/bin/typst \
    && rm -rf /tmp/typst.tar.xz /tmp/typst-x86_64-unknown-linux-musl

USER vscode
ENV HOME=/home/vscode \
    CARGO_HOME=/home/vscode/.cargo \
    RUSTUP_HOME=/home/vscode/.rustup \
    PATH=/home/vscode/.cargo/bin:$PATH \
    CARGO_BUILD_JOBS=2 \
    CARGO_PROFILE_DEV_DEBUG=0

# Read the project's pinned toolchain and prime the locked dependency cache.
# No source code or manuscript data is included in the published image.
WORKDIR /tmp/stesura-deps
COPY --chown=vscode:vscode Cargo.toml Cargo.lock rust-toolchain.toml ./
RUN curl --proto '=https' --tlsv1.2 --fail --silent --show-error --location --retry 3 \
    https://sh.rustup.rs -o /tmp/rustup-init.sh \
    && sh /tmp/rustup-init.sh -y --no-modify-path --default-toolchain none \
    && rm /tmp/rustup-init.sh \
    && rustup toolchain install "$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)" \
        --profile minimal --component rustfmt --component clippy \
    && rustup default "$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)" \
    && mkdir src && touch src/lib.rs src/main.rs \
    && cargo fetch --locked

# The GNOME 50 SDK uses the Freedesktop 25.08 Rust extension.
# Skip optional related runtimes; no nested sandbox is needed for downloads.
COPY --chown=vscode:vscode flatpak/io.github.paolo_santucci.Stesura.json /tmp/stesura-deps/flatpak.json
RUN flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo \
    && dbus-run-session -- flatpak install --user --noninteractive --no-related flathub \
       "$(python3 -c 'import json; m=json.load(open("flatpak.json")); print(m["runtime"]+"//"+m["runtime-version"])')" \
       "$(python3 -c 'import json; m=json.load(open("flatpak.json")); print(m["sdk"]+"//"+m["runtime-version"])')" \
       org.freedesktop.Sdk.Extension.rust-stable//25.08
WORKDIR /home/vscode
