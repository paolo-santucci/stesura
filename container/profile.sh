# shellcheck shell=sh
# SPDX-License-Identifier: GPL-3.0-only
#
# container/profile.sh — installed as /etc/profile.d/10-stesura.sh and
# sourced from /etc/bash.bashrc.
#
# The image sets these variables with ENV, but not every way of entering a
# container keeps that environment: `su -`, SSH, some terminal integrations
# and `exec` wrappers start from a clean or host environment. This file gives
# every shell the same defaults. A value that is already set is never
# overridden.
#
# POSIX sh: /etc/profile is read by sh and dash as well as bash.

export LANG="${LANG:-C.UTF-8}"

# rustup and the pinned toolchain live in /opt/rustup, the rustup proxies
# (cargo, rustc, rustfmt, clippy) in /opt/cargo/bin. CARGO_HOME stays at its
# default, ~/.cargo: the crate cache and `cargo install` belong to the user.
export RUSTUP_HOME="${RUSTUP_HOME:-/opt/rustup}"

case ":${PATH}:" in
    *":/opt/cargo/bin:"*) ;;
    *) PATH="/opt/cargo/bin:${PATH}" ;;
esac
case ":${PATH}:" in
    *":${HOME}/.cargo/bin:"*) ;;
    *) PATH="${HOME}/.cargo/bin:${PATH}" ;;
esac
export PATH

# Marker so the helper scripts can tell that these defaults are loaded.
export STESURA_DEV_PROFILE=1
