#!/bin/sh
# The application smoke and the keyboard smoke of the shell with one optional module, or
# with none (R-17).
#
#   module_smoke.sh build DIR NAME   builds the application into DIR
#   module_smoke.sh run DIR NAME     both smokes of that build
#
# NAME is a feature of the application, or "none". Builds are made one after another,
# because they share the target folder; runs may be made together, and beside a build.
set -eu
action=$1
binaries=$2
name=$3
case "$action" in
build)
    mkdir -p "$binaries"
    if [ "$name" = none ]; then
        cargo build --locked -p stesura
    else
        cargo build --locked -p stesura --features "$name"
    fi
    cp target/debug/stesura "$binaries/stesura-$name"
    ;;
run)
    binary="$binaries/stesura-$name"
    if [ "$name" = none ]; then
        golden=smoke-en
        set --
    else
        golden="smoke-en-$name"
        set -- --features "$name"
    fi
    # xvfb-run merges stderr into stdout, so the redirect is inside it.
    # shellcheck disable=SC2016  # the inner shell expands them
    xvfb-run -a dbus-run-session -- sh -c '"$1" --smoke > "$2"' smoke "$binary" "$binaries/$golden.txt"
    diff -u "tests/golden/$golden.txt" "$binaries/$golden.txt"
    xvfb-run -a dbus-run-session -- python3 tests/keyboard_smoke.py --binary "$binary" "$@"
    ;;
*)
    echo "unknown action: $action" >&2
    exit 2
    ;;
esac
