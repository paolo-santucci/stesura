#!/bin/sh
# Install into an explicit staging prefix; never default to a host directory.
set -eu
if [ "$#" -ne 2 ] || [ -z "$2" ] || [ "$2" = / ]; then
    echo "Usage: install.sh BINARY STAGING_PREFIX" >&2
    exit 2
fi
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
id=io.github.paolo_santucci.Stesura
install -Dm755 "$1" "$2/bin/stesura"
install -Dm644 "$root/data/$id.desktop" "$2/share/applications/$id.desktop"
install -Dm644 "$root/data/$id.metainfo.xml" "$2/share/metainfo/$id.metainfo.xml"
# Use the current repository artwork without modifying its source.
install -Dm644 "$root/design/icons/stesura.svg" "$2/share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 "$root/design/icons/stesura-symbolic.svg" "$2/share/icons/hicolor/symbolic/apps/$id-symbolic.svg"
