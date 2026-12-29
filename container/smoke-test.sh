#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# shellcheck disable=SC2317,SC2329 # hooks and helpers are called by the framework
#
# container/smoke-test.sh — installed as `stesura-smoke-test`. The common
# checks (user, environment, git, gh, git-filter-repo, vim, ripgrep and just
# exercised, host integration, the checkout) come from
# container/common/lib/smoke.sh; this file adds Stesura's. Levels, each one
# including the previous:
#
#   (default)   image: the pinned Rust toolchain with rustfmt and Clippy (a
#               crate is built and run), GTK >= 4.22 and libadwaita >= 1.9
#               (the GNOME 50 floor) with Pango (a GTK 4 program is compiled
#               and linked), Typst (a PDF is produced and read back),
#               Pandoc (book-format Markdown is converted), the
#               desktop validators, Xvfb, D-Bus, the AT-SPI accessibility
#               bus (a GTK 4 window is read back through it), the Flatpak
#               runtimes, the crate cache seed. No repository, no network.
#   --project   also the checkout: its toolchain is installed, Cargo.lock is
#               committed and resolves offline, the workspace has exactly its
#               two packages, the packaging and Flatpak contract tests, the
#               desktop file and the AppStream metadata validate, and the
#               core tests pass.
#   --full      also what application.yml runs: the workspace build and tests,
#               the headless application smoke run, strict Clippy and
#               rustfmt.
#
# Exit status: 0 when every check passed (warnings allowed), 1 otherwise.

CC_PROJECT=stesura
CC_ENV_VARS=(RUSTUP_HOME)
CC_EXTRA_TOOLS=(curl jq shellcheck python3 cargo rustc gcc gdb pkg-config typst pandoc pdfinfo xdotool msgfmt xgettext msgmerge desktop-file-validate appstreamcli flatpak flatpak-builder xvfb-run dbus-run-session bash)
CC_ROOT="${CC_ROOT:-/usr/local/lib/common-container}"

cc_is_checkout() {
    [[ -n "$1" && -f "$1/Cargo.toml" && -f "$1/rust-toolchain.toml" ]] \
        && grep -q '^name = "stesura"$' "$1/Cargo.toml"
}

# shellcheck source=lib/smoke.sh
. "$CC_ROOT/lib/smoke.sh"
# shellcheck source=stacks/rust/smoke.sh
. "$CC_ROOT/stacks/rust/smoke.sh"

shellcheck_works() {
    printf '#!/usr/bin/env bash\necho "ok"\n' > "$CC_WORK/s.sh" && shellcheck "$CC_WORK/s.sh"
}

gtk4_compiles() {
    local -a adw_flags
    printf '#include <adwaita.h>\nint main(void) { return gtk_get_major_version() == 4 ? 0 : 1; }\n' > "$CC_WORK/adw.c" \
        && read -r -a adw_flags <<<"$(pkg-config --cflags --libs libadwaita-1 gtk4)" \
        && cc -o "$CC_WORK/adw" "$CC_WORK/adw.c" "${adw_flags[@]}" \
        && "$CC_WORK/adw"
}

typst_works() {
    printf '= Smoke\n\nHello from Stesura.\n' > "$CC_WORK/doc.typ" \
        && typst compile "$CC_WORK/doc.typ" "$CC_WORK/doc.pdf" \
        && pdfinfo "$CC_WORK/doc.pdf" | grep -q '^Pages: *1$'
}

# The constructs the book format takes from Pandoc's Markdown reader: a rule,
# an identifier on an empty span, emphasis and an underlined span.
pandoc_works() {
    local want
    printf '***\n\n[]{#s-1}\n\nUna *prova* [viva]{.underline}.\n' \
        | pandoc -f markdown -t html > "$CC_WORK/doc.html" || return 1
    for want in '<hr />' 'id="s-1"' '<em>prova</em>' '<u>viva</u>'; do
        grep -qF "$want" "$CC_WORK/doc.html" || return 1
    done
}

# A GTK 4 window with one button, run under Xvfb and a private session D-Bus;
# pyatspi must find the button, by role and name, on the accessibility bus
# that D-Bus starts on demand (at-spi2-core). GTK aborts without that bus.
a11y_bus_works() {
    local -a gtk_flags
    cat > "$CC_WORK/a11y.c" <<'C'
#include <gtk/gtk.h>
static gboolean quit(gpointer loop) { g_main_loop_quit(loop); return G_SOURCE_REMOVE; }
int main(void) {
    g_set_prgname("stesura-a11y-probe");
    gtk_init();
    GtkWidget *window = gtk_window_new();
    gtk_window_set_title(GTK_WINDOW(window), "Accessibility probe");
    gtk_window_set_child(GTK_WINDOW(window), gtk_button_new_with_label("Probe button"));
    gtk_window_present(GTK_WINDOW(window));
    GMainLoop *loop = g_main_loop_new(NULL, FALSE);
    g_timeout_add_seconds(30, quit, loop);
    g_main_loop_run(loop);
    return 0;
}
C
    cat > "$CC_WORK/a11y.py" <<'PY'
import sys
import time

import pyatspi


def has_probe_button(node, depth=0):
    # Depth-first search of one application's accessibility tree for the
    # probe's push button; the bound stops a malformed tree from looping.
    if node is None or depth > 20:
        return False
    if node.getRole() == pyatspi.ROLE_PUSH_BUTTON and node.name == "Probe button":
        return True
    return any(has_probe_button(node.getChildAtIndex(i), depth + 1) for i in range(node.childCount))


# The probe registers a moment after it starts: poll the desktop until then.
deadline = time.monotonic() + 20
while time.monotonic() < deadline:
    for app in pyatspi.Registry.getDesktop(0):
        if app is not None and app.name == "stesura-a11y-probe" and has_probe_button(app):
            sys.exit(0)
    time.sleep(0.5)
sys.exit(1)
PY
    read -r -a gtk_flags <<<"$(pkg-config --cflags --libs gtk4)" \
        && cc -o "$CC_WORK/a11y" "$CC_WORK/a11y.c" "${gtk_flags[@]}" \
        || return 1
    # shellcheck disable=SC2016 # expanded by the inner shell, on purpose
    XDG_RUNTIME_DIR="$CC_WORK" xvfb-run -a dbus-run-session -- sh -c '
        "$1" & probe=$!
        python3 -I "$2"; rc=$?
        kill "$probe" 2>/dev/null
        exit "$rc"' sh "$CC_WORK/a11y" "$CC_WORK/a11y.py"
}

smoke_run() {
    local runtime rc
    runtime=$(mktemp -d)
    XDG_RUNTIME_DIR="$runtime" xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke
    rc=$?
    rm -rf "$runtime"
    return "$rc"
}

cc_smoke_image() {
    local pc ref
    cc_check "shellcheck lints a script" shellcheck_works
    cc_rust_smoke rustfmt clippy

    cc_section "GNOME libraries, publication and packaging tools"
    if pkg-config --atleast-version=4.22 gtk4; then
        cc_ok "GTK $(pkg-config --modversion gtk4) (>= 4.22, the GNOME 50 floor)"
    else
        cc_bad "gtk4" "pkg-config finds no GTK 4.22 or newer"
    fi
    if pkg-config --atleast-version=1.9 libadwaita-1; then
        cc_ok "libadwaita $(pkg-config --modversion libadwaita-1) (>= 1.9, the GNOME 50 floor)"
    else
        cc_bad "libadwaita-1" "pkg-config finds no libadwaita 1.9 or newer"
    fi
    for pc in pango pangocairo libsoup-3.0 libsecret-1; do
        if pkg-config --exists "$pc"; then
            cc_ok "pkg-config finds $pc $(pkg-config --modversion "$pc")"
        else
            cc_bad "pkg-config $pc" "pkg-config cannot find $pc"
        fi
    done
    cc_check "cc compiles and links a GTK 4 / libadwaita program" gtk4_compiles
    cc_check "typst compiles a document and pdfinfo reads the PDF" typst_works
    cc_check "pandoc reads the book format's Markdown constructs" pandoc_works
    # shellcheck disable=SC2016 # expanded by the inner shell, on purpose
    cc_check "Xvfb starts a display (xvfb-run)" xvfb-run -a sh -c 'test -n "$DISPLAY"'
    # shellcheck disable=SC2016 # expanded by the inner shell, on purpose
    cc_check "a private session D-Bus starts (dbus-run-session)" dbus-run-session -- sh -c 'test -n "$DBUS_SESSION_BUS_ADDRESS"'
    cc_check "a GTK 4 window is readable through the AT-SPI accessibility bus" a11y_bus_works
    for ref in org.gnome.Platform//50 org.gnome.Sdk//50 org.freedesktop.Sdk.Extension.rust-stable//25.08; do
        cc_check "Flatpak runtime installed: $ref" flatpak info --system "$ref"
    done
}

# Exactly the application and the core: a missing or extra member would let the
# workspace-wide gates cover something else than CI does.
workspace_members_ok() {
    local metadata
    metadata=$(cargo metadata --locked --offline --format-version 1 --no-deps) || return 1
    jq -e '[.packages[].name] | sort == ["stesura", "stesura-core"]' <<<"$metadata" >/dev/null
}

# --project and --full, run inside the checkout.
cc_smoke_project() {
    local want image
    cc_section "Stesura checkout"
    cc_rust_project_smoke --locked
    want=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
    image=$(cat "${RUSTUP_HOME:-/opt/rustup}/cc-toolchain" 2>/dev/null || true)
    [[ "$want" == "$image" ]] \
        || cc_warn "the checkout pins Rust $want but the image was built for ${image:-?}: pull a newer image"
    if git ls-files --error-unmatch Cargo.lock >/dev/null 2>&1; then
        cc_ok "Cargo.lock is committed"
    else
        cc_bad "Cargo.lock" "Cargo.lock is not tracked by git"
    fi

    cc_section "Contract tests and core tests"
    cc_check "workspace members are stesura and stesura-core" workspace_members_ok
    cc_check "python3 tests/test_packaging.py" python3 tests/test_packaging.py
    cc_check "python3 tests/test_flatpak.py" python3 tests/test_flatpak.py
    cc_check "desktop-file-validate" desktop-file-validate data/io.github.paolo_santucci.Stesura.desktop
    cc_check "appstreamcli validate --no-net" appstreamcli validate --no-net data/io.github.paolo_santucci.Stesura.metainfo.xml
    cc_check "cargo test --locked -p stesura-core" cargo test --locked -p stesura-core

    if cc_level_at_least full; then
        cc_section "Full verification (what application.yml runs)"
        cc_check "cargo test --locked --workspace" cargo test --locked --workspace
        cc_check "application smoke (xvfb-run dbus-run-session cargo run -p stesura -- --smoke)" smoke_run
        cc_check "cargo clippy --workspace --all-targets -D warnings" cargo clippy --locked --workspace --all-targets -- -D warnings
        cc_check "cargo fmt --check" cargo fmt --all -- --check
    fi
}

cc_smoke_main "$@"
