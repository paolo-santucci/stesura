#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# shellcheck disable=SC2317,SC2329 # hooks are called by the framework
#
# container/bootstrap.sh — installed as `stesura-bootstrap`. Sets up what the
# image cannot carry (container/common/RULES.md, section 6). The common steps
# (git identity, GitHub CLI, checkout or --clone, safe.directory, smoke test,
# summary) come from container/common/lib/bootstrap.sh; this file adds
# Stesura's:
#
#   - the Rust toolchain the checkout's rust-toolchain.toml pins, if the
#     image has another one
#   - the crate cache: the image's seed copied into ~/.cargo, then completed
#     for the checkout's Cargo.lock (cargo fetch --locked)
#
# --clone checks out feature/application, the authorized implementation
# branch (STESURA_REPO_BRANCH overrides it). No manuscript data, credential
# or signing material is set up here or stored in the image.
#
# Idempotent: every step checks before it changes anything. It never needs
# root.

CC_PROJECT=stesura
CC_REPO_URL="${STESURA_REPO_URL:-https://github.com/paolo-santucci/stesura.git}"
CC_REPO_BRANCH="${STESURA_REPO_BRANCH:-feature/application}"
CC_ROOT="${CC_ROOT:-/usr/local/lib/common-container}"

cc_is_checkout() {
    [[ -n "$1" && -f "$1/Cargo.toml" && -f "$1/rust-toolchain.toml" ]] \
        && grep -q '^name = "stesura"$' "$1/Cargo.toml"
}

# shellcheck source=lib/bootstrap.sh
. "$CC_ROOT/lib/bootstrap.sh"
# shellcheck source=stacks/rust/bootstrap.sh
. "$CC_ROOT/stacks/rust/bootstrap.sh"

cc_project_steps() {
    cc_rust_toolchain_step
    cc_cargo_seed_step --locked
}

cc_bootstrap_main "$@"
