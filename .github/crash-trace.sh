#!/bin/sh
# Shows where a program crashed in CI. A crash that happens once in many runs leaves
# nothing else to go by.
#
#   crash-trace.sh keep           the kernel keeps the memory of a program that crashes
#   crash-trace.sh show           prints the stack of every thread of each one kept
#
# "store" is what the kernel itself runs. Only synthetic data is ever in that memory,
# and it stays on the runner.
set -eu
cores=/tmp/stesura-cores
case "$1" in
keep)
    mkdir -p "$cores"
    chmod 777 "$cores"
    install -m 755 "$0" "$cores/store"
    # A program after the bar gets the memory whatever the limit of the shell is.
    # %E is the path of the program that crashed, with ! for each /.
    echo "|$cores/store store %p %E" | sudo tee /proc/sys/kernel/core_pattern > /dev/null
    ;;
store)
    cat > "$cores/core.$2.$3"
    chmod 644 "$cores/core.$2.$3"
    ;;
show)
    ls "$cores"/core.* > /dev/null 2>&1 || { echo "No crash was kept."; exit 0; }
    command -v gdb > /dev/null || sudo apt-get install -y -qq gdb > /dev/null
    for core in "$cores"/core.*; do
        echo "== $core"
        kept=${core##*/core.}
        program=$(printf '%s' "${kept#*.}" | tr '!' /)
        DEBUGINFOD_URLS=https://debuginfod.ubuntu.com \
            gdb -batch -iex 'set debuginfod enabled on' -ex 'info threads' -ex 'bt 60' \
            -ex 'thread apply all bt 20' "$program" "$core" 2>&1 | grep -v '^\[New LWP\|Downloading'
    done
    ;;
esac
