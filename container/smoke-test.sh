#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only

# The *_works helpers below are called indirectly through check(); shellcheck
# cannot see that and reports them as unreachable (SC2317) or never invoked
# (SC2329, newer releases).
# shellcheck disable=SC2317,SC2329
#
# container/smoke-test.sh — health checks for the Stesura development
# container. Installed in the image as `stesura-smoke-test`.
#
# Levels, each one including the previous:
#
#   (default)   image: user, locale, required tools (exercised, not just found
#               on PATH), the pinned Rust toolchain with rustfmt and Clippy (a
#               crate is built and run), GTK 4 / libadwaita / Pango (a GTK 4
#               program is compiled and linked), Typst (a PDF is produced and
#               read back), the desktop validators, Xvfb, D-Bus, the Flatpak
#               runtimes, the crate cache seed, and what the host passed in
#               (display, GPU render node, session bus). No repository, no
#               network.
#   --project   also the checkout in the current directory (or --repo DIR):
#               git can read it, its toolchain is installed, Cargo.lock
#               resolves offline, the packaging and Flatpak contract tests,
#               the desktop file and the AppStream metadata validate, and the
#               domain tests pass.
#   --full      also what application.yml runs: the native build and tests,
#               the headless application smoke run, strict Clippy and
#               rustfmt.
#
# Exit status: 0 when every check passed (warnings allowed), 1 otherwise.
# Every failing check prints what is wrong; the run does not stop at the first
# failure, so one invocation reports everything that needs fixing.

set -uo pipefail

LEVEL="image"
REPO_DIR=""

usage() {
    cat <<'USAGE'
Usage: stesura-smoke-test [--project | --full] [--repo DIR]

  (no flag)    check the image and what the host passed in (display, GPU, bus)
  --project    also check the repository, its contract tests and domain tests
  --full       also run what application.yml runs (tests, smoke, Clippy, fmt)
  --repo DIR   repository to check (default: the git top level of the current
               directory)
  -h, --help   show this help
USAGE
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --project)  LEVEL="project" ;;
        --full)     LEVEL="full" ;;
        --repo)     [[ $# -ge 2 ]] || { echo "--repo needs a directory" >&2; exit 2; }
                    REPO_DIR="$2"; shift ;;
        --repo=*)   REPO_DIR="${1#*=}" ;;
        -h|--help)  usage; exit 0 ;;
        *)          echo "Unknown option: $1" >&2; usage >&2; exit 2 ;;
    esac
    shift
done

# ---------------------------------------------------------------------------
# Environment defaults. The image sets most of these with ENV, but `su -`, SSH
# and some terminal integrations can drop them. Record which ones the calling
# shell lacked (reported below), then load the image's defaults so the rest
# of the checks test the installation rather than the entry point.
# ---------------------------------------------------------------------------
MISSING_ENV=()
[[ -n "${RUSTUP_HOME:-}" ]] || MISSING_ENV+=("RUSTUP_HOME")
PROFILE=/etc/profile.d/10-stesura.sh
[[ -r "$PROFILE" ]] || PROFILE="$(dirname "$(readlink -f "$0")")/profile.sh"
# shellcheck source-path=SCRIPTDIR source=profile.sh
[[ -r "$PROFILE" ]] && . "$PROFILE"

# ---------------------------------------------------------------------------
# Reporting
# ---------------------------------------------------------------------------
PASS=0
FAIL=0
WARN=0
FAILED_CHECKS=()

if [[ -t 1 ]]; then
    C_OK=$'\e[32m'; C_FAIL=$'\e[31m'; C_WARN=$'\e[33m'; C_HEAD=$'\e[1m'; C_OFF=$'\e[0m'
else
    C_OK=""; C_FAIL=""; C_WARN=""; C_HEAD=""; C_OFF=""
fi

section() { printf '\n%s== %s ==%s\n' "$C_HEAD" "$*" "$C_OFF"; }
ok()      { PASS=$((PASS + 1)); printf '  %sPASS%s  %s\n' "$C_OK" "$C_OFF" "$*"; }
warn()    { WARN=$((WARN + 1)); printf '  %sWARN%s  %s\n' "$C_WARN" "$C_OFF" "$*"; }
# bad <check name> [explanation]: the explanation, when given, is what is printed.
bad()     { FAIL=$((FAIL + 1)); FAILED_CHECKS+=("[$1]"); printf '  %sFAIL%s  %s\n' "$C_FAIL" "$C_OFF" "${2:-$1}"; }

# check <description> <command...>: PASS when the command exits 0. On failure
# the last lines of its output are shown so the cause is visible.
check() {
    local desc="$1"; shift
    local out
    if out=$("$@" 2>&1); then
        ok "$desc"
    else
        bad "$desc"
        printf '%s\n' "$out" | tail -n 15 | sed 's/^/        | /'
    fi
}

# tool_version <tool>: the first output line that carries a version number.
tool_version() {
    local flag="--version"
    case "$1" in pdfinfo) flag="-v" ;; dbus-run-session|xvfb-run|desktop-file-validate) echo "(present)"; return ;; esac
    local out line
    out=$("$1" "$flag" 2>&1)
    # Capture first: grep -m 1 on a pipe could SIGPIPE the tool under pipefail.
    line=$(grep -m 1 -E '[0-9]+\.[0-9]+|[0-9a-f]{12}' <<<"$out")
    echo "${line:-(no version output)}"
}

WORK=$(mktemp -d "${TMPDIR:-/tmp}/stesura-smoke.XXXXXX")
trap 'rm -rf "$WORK"' EXIT

# ---------------------------------------------------------------------------
# 1. User and shell environment
# ---------------------------------------------------------------------------
section "User and environment"

if [[ "$(id -u)" -ne 0 ]]; then
    ok "running as non-root user '$(id -un)' (uid $(id -u))"
else
    bad "non-root user" "running as root: start the container as the development user (uid 1000)"
fi

if [[ -n "${HOME:-}" && -d "$HOME" && -w "$HOME" ]]; then
    ok "HOME ($HOME) exists and is writable"
else
    bad "writable HOME" "HOME '${HOME:-<unset>}' is missing or not writable"
fi

if [[ ${#MISSING_ENV[@]} -eq 0 ]]; then
    ok "image environment variables present in this shell"
elif [[ -r /etc/profile.d/10-stesura.sh ]]; then
    warn "this shell lacked ${MISSING_ENV[*]} (entered without the image's ENV: su -, SSH, a terminal integration?). Defaults loaded for this run; open a login shell (bash -l) to get them in your shell"
else
    bad "image environment" "this shell lacks ${MISSING_ENV[*]} and the image has no /etc/profile.d/10-stesura.sh: pull a newer image"
fi

charmap=$(locale charmap 2>/dev/null || true)
if [[ "$charmap" == "UTF-8" ]]; then
    ok "locale charmap is UTF-8 (LANG=${LANG:-unset})"
else
    bad "UTF-8 locale" "locale charmap is '$charmap', expected UTF-8"
fi

# ---------------------------------------------------------------------------
# 2. Command-line tools: each one is exercised, not only located.
# ---------------------------------------------------------------------------
section "Command-line tools"

for tool in git gh git-filter-repo vim rg curl jq shellcheck python3 cargo rustc gcc gdb pkg-config typst pdfinfo xdotool desktop-file-validate appstreamcli flatpak flatpak-builder xvfb-run dbus-run-session bash; do
    if command -v "$tool" >/dev/null 2>&1; then
        ok "$tool on PATH: $(tool_version "$tool")"
    elif [[ "$tool" == git-filter-repo ]] && git filter-repo --version >/dev/null 2>&1; then
        # Fedora installs it in git's exec path, not on PATH.
        ok "git-filter-repo in git's exec path: $(git filter-repo --version 2>&1)"
    else
        bad "$tool installed" "$tool not found on PATH"
    fi
done

# git: create a repository and a commit.
git_works() {
    local r="$WORK/git-basic"
    git init -q -b main "$r" \
        && printf 'hello\n' > "$r/a.txt" \
        && git -C "$r" add a.txt \
        && git -C "$r" -c user.name=smoke -c user.email=smoke@example.invalid commit -q -m init \
        && [[ "$(git -C "$r" rev-list --count HEAD)" == 1 ]]
}
check "git can init, add and commit" git_works

# git-filter-repo: rewrite history to drop a path and confirm it is gone.
filter_repo_works() {
    local r="$WORK/git-filter"
    git init -q -b main "$r" || return 1
    printf 'keep\n' > "$r/keep.txt"
    printf 'secret\n' > "$r/secret.txt"
    git -C "$r" add . || return 1
    git -C "$r" -c user.name=smoke -c user.email=smoke@example.invalid commit -q -m init || return 1
    git -C "$r" filter-repo --force --quiet --invert-paths --path secret.txt || return 1
    [[ -z "$(git -C "$r" log --all --format= --name-only -- secret.txt)" ]] \
        && [[ -n "$(git -C "$r" ls-files keep.txt)" ]]
}
check "git filter-repo rewrites history (drops a path)" filter_repo_works

# ripgrep: find a known line, and only that line.
rg_works() {
    local d="$WORK/rg"
    mkdir -p "$d" \
        && printf 'alpha\nneedle 42\nomega\n' > "$d/f.txt" \
        && [[ "$(rg --no-filename --no-line-number 'needle \d+' "$d")" == "needle 42" ]]
}
check "ripgrep finds a pattern" rg_works

# vim: edit a file headlessly (Ex mode, no user vimrc) and check the result.
vim_works() {
    local f="$WORK/vim.txt"
    printf 'one\n' > "$f" \
        && vim -N -u NONE -i NONE -es -c 'normal! Gotwo' -c 'wq' "$f" </dev/null \
        && [[ "$(cat "$f")" == $'one\ntwo' ]]
}
check "vim edits a file in Ex mode" vim_works

# gh: the binary works offline; authentication is the bootstrap script's job.
check "gh runs (help, no network)" gh help
if gh auth status >/dev/null 2>&1 || [[ -n "${GH_TOKEN:-}${GITHUB_TOKEN:-}" ]]; then
    ok "gh is authenticated (or a GH_TOKEN/GITHUB_TOKEN is set)"
else
    warn "gh is not authenticated: run 'stesura-bootstrap' (or 'gh auth login') when you need GitHub"
fi

shellcheck_works() {
    printf '#!/usr/bin/env bash\necho "ok"\n' > "$WORK/s.sh" && shellcheck "$WORK/s.sh"
}
check "shellcheck lints a script" shellcheck_works

# ---------------------------------------------------------------------------
# 3. Rust
# ---------------------------------------------------------------------------
section "Rust"

IMAGE_TOOLCHAIN=$(cat "${RUSTUP_HOME:-/opt/rustup}/stesura-toolchain" 2>/dev/null || true)
rv=$(rustc --version 2>/dev/null | awk '{print $2}')
if [[ -z "$rv" ]]; then
    bad "rustc" "rustc does not run (RUSTUP_HOME=${RUSTUP_HOME:-<unset>})"
elif [[ -z "$IMAGE_TOOLCHAIN" ]]; then
    warn "rustc $rv (the image does not record its toolchain pin)"
elif [[ "$rv" == "$IMAGE_TOOLCHAIN" ]]; then
    ok "rustc $rv, the toolchain the image was built for"
else
    warn "rustc is $rv, the image was built for $IMAGE_TOOLCHAIN (a rust-toolchain.toml override?)"
fi
check "cargo fmt is installed" cargo fmt --version
check "cargo clippy is installed" cargo clippy --version

# Build and run a crate offline: compiler, linker and std work for this user.
cargo_works() {
    local d="$WORK/hello"
    mkdir -p "$d/src" \
        && printf '[package]\nname = "hello"\nversion = "0.1.0"\nedition = "2021"\n' > "$d/Cargo.toml" \
        && printf 'fn main() { println!("{}", (1..=3).sum::<u32>()); }\n' > "$d/src/main.rs" \
        && [[ "$(cd "$d" && cargo run --quiet --offline 2>&1)" == "6" ]]
}
check "cargo builds and runs a crate (offline)" cargo_works

CARGO_DIR="${CARGO_HOME:-$HOME/.cargo}"
if compgen -G "/opt/cargo-seed/registry/cache/*/*.crate" >/dev/null; then
    ok "crate cache seeded in the image ($(compgen -G '/opt/cargo-seed/registry/cache/*/*.crate' | wc -l) crates)"
    if compgen -G "$CARGO_DIR/registry/cache/*/*.crate" >/dev/null; then
        ok "crate cache present in $CARGO_DIR"
    else
        warn "$CARGO_DIR has no crates yet: run 'stesura-bootstrap' (copies the seed) or the first build downloads them"
    fi
else
    bad "crate seed" "no crate cache under /opt/cargo-seed: rebuild or pull the image"
fi

# ---------------------------------------------------------------------------
# 4. GNOME libraries, publication and packaging tools
# ---------------------------------------------------------------------------
section "GNOME libraries, publication and packaging tools"

if pkg-config --atleast-version=4.8 gtk4; then
    ok "GTK $(pkg-config --modversion gtk4) (>= 4.8, the gtk4 crate's v4_8 feature)"
else
    bad "gtk4" "pkg-config finds no GTK 4.8 or newer"
fi
for pc in libadwaita-1 pango pangocairo; do
    if pkg-config --exists "$pc"; then
        ok "pkg-config finds $pc $(pkg-config --modversion "$pc")"
    else
        bad "pkg-config $pc" "pkg-config cannot find $pc"
    fi
done

gtk4_compiles() {
    printf '#include <adwaita.h>\nint main(void) { return gtk_get_major_version() == 4 ? 0 : 1; }\n' > "$WORK/adw.c" \
        && read -r -a adw_flags <<<"$(pkg-config --cflags --libs libadwaita-1 gtk4)" \
        && cc -o "$WORK/adw" "$WORK/adw.c" "${adw_flags[@]}" \
        && "$WORK/adw"
}
check "cc compiles and links a GTK 4 / libadwaita program" gtk4_compiles

typst_works() {
    printf '= Smoke\n\nHello from Stesura.\n' > "$WORK/doc.typ" \
        && typst compile "$WORK/doc.typ" "$WORK/doc.pdf" \
        && pdfinfo "$WORK/doc.pdf" | grep -q '^Pages: *1$'
}
check "typst compiles a document and pdfinfo reads the PDF" typst_works

# shellcheck disable=SC2016 # expanded by the inner shell, on purpose
check "Xvfb starts a display (xvfb-run)" xvfb-run -a sh -c 'test -n "$DISPLAY"'
# shellcheck disable=SC2016 # expanded by the inner shell, on purpose
check "a private session D-Bus starts (dbus-run-session)" dbus-run-session -- sh -c 'test -n "$DBUS_SESSION_BUS_ADDRESS"'

for ref in org.gnome.Platform//50 org.gnome.Sdk//50 org.freedesktop.Sdk.Extension.rust-stable//25.08; do
    check "Flatpak runtime installed: $ref" flatpak info --system "$ref"
done

# ---------------------------------------------------------------------------
# 5. What the host passed in: display, GPU, session bus. All optional:
#    builds, tests and the smoke run work headless.
# ---------------------------------------------------------------------------
section "Host integration"

if [[ -n "${WAYLAND_DISPLAY:-}" ]]; then
    check "Wayland display reachable (wayland-info)" wayland-info
elif [[ -n "${DISPLAY:-}" ]]; then
    ok "X11 display set (DISPLAY=$DISPLAY)"
else
    warn "no display: the app runs headless only (xvfb-run); tests do not need one"
fi

if compgen -G '/dev/dri/renderD*' >/dev/null; then
    ok "GPU render node present ($(compgen -G '/dev/dri/renderD*' | head -n 1))"
else
    warn "no GPU render node: GTK renders in software"
fi

if [[ -n "${DBUS_SESSION_BUS_ADDRESS:-}" ]]; then
    ok "session D-Bus available"
else
    warn "no session D-Bus: run the app under dbus-run-session"
fi

# ---------------------------------------------------------------------------
# 6. Repository (--project / --full)
# ---------------------------------------------------------------------------
if [[ "$LEVEL" != "image" ]]; then
    section "Repository"

    if [[ -z "$REPO_DIR" ]]; then
        REPO_DIR=$(git rev-parse --show-toplevel 2>/dev/null || pwd)
    fi

    if [[ ! -f "$REPO_DIR/Cargo.toml" ]] || ! grep -q '^name = "stesura"$' "$REPO_DIR/Cargo.toml"; then
        bad "repository" "'$REPO_DIR' is not a Stesura checkout: run 'stesura-bootstrap --clone' or pass --repo DIR"
        REPO_DIR=""
    fi
fi

if [[ -n "$REPO_DIR" && "$LEVEL" != "image" ]]; then
    ok "Stesura checkout found at $REPO_DIR"
    cd "$REPO_DIR" || exit 1

    if git status --porcelain >/dev/null 2>&1; then
        ok "git can read the checkout"
    else
        bad "git safe.directory" "git refuses the checkout: run 'stesura-bootstrap' (adds it to safe.directory)"
    fi

    if [[ -w "$REPO_DIR" ]]; then
        ok "checkout is writable by $(id -un)"
    else
        bad "writable checkout" "$REPO_DIR is not writable by $(id -un): with rootless Podman use --userns=keep-id:uid=1000,gid=1000 (see CONTAINER.md)"
    fi

    want=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
    if rustup toolchain list 2>/dev/null | grep -q "^$want-"; then
        ok "Rust $want (rust-toolchain.toml) is installed"
    else
        bad "Rust toolchain" "the checkout pins Rust $want, which is not installed: run 'stesura-bootstrap' or pull a newer image"
    fi
    [[ "$want" == "$IMAGE_TOOLCHAIN" ]] \
        || warn "the checkout pins Rust $want but the image was built for ${IMAGE_TOOLCHAIN:-?}: pull a newer image"

    if git ls-files --error-unmatch Cargo.lock >/dev/null 2>&1; then
        ok "Cargo.lock is committed"
    else
        bad "Cargo.lock" "Cargo.lock is not tracked by git"
    fi

    if cargo fetch --locked --offline --quiet >/dev/null 2>&1; then
        ok "every crate in Cargo.lock is cached (offline builds work)"
    else
        check "cargo fetch --locked (network)" cargo fetch --locked --quiet
    fi

    section "Contract tests and domain tests"
    check "python3 tests/test_packaging.py" python3 tests/test_packaging.py
    check "python3 tests/test_flatpak.py" python3 tests/test_flatpak.py
    check "desktop-file-validate" desktop-file-validate data/io.github.paolo_santucci.Stesura.desktop
    check "appstreamcli validate --no-net" appstreamcli validate --no-net data/io.github.paolo_santucci.Stesura.metainfo.xml
    check "cargo test --locked --no-default-features (domain)" cargo test --locked --no-default-features

    if [[ "$LEVEL" == "full" ]]; then
        section "Full verification (what application.yml runs)"
        check "cargo test --locked (native)" cargo test --locked
        smoke_run() {
            local runtime rc
            runtime=$(mktemp -d)
            XDG_RUNTIME_DIR="$runtime" xvfb-run -a dbus-run-session -- cargo run --locked -- --smoke
            rc=$?
            rm -rf "$runtime"
            return "$rc"
        }
        check "application smoke (xvfb-run dbus-run-session cargo run -- --smoke)" smoke_run
        check "cargo clippy --all-targets -D warnings" cargo clippy --locked --all-targets -- -D warnings
        check "cargo fmt --check" cargo fmt --all -- --check
    fi
fi

# ---------------------------------------------------------------------------
# Summary
# ---------------------------------------------------------------------------
printf '\n%sSummary (%s level):%s %d passed, %d warnings, %d failed\n' \
    "$C_HEAD" "$LEVEL" "$C_OFF" "$PASS" "$WARN" "$FAIL"
if [[ "$FAIL" -gt 0 ]]; then
    printf '%sFailed:%s %s\n' "$C_FAIL" "$C_OFF" "${FAILED_CHECKS[*]}"
    exit 1
fi
echo "The development environment is healthy."
exit 0
