#!/bin/sh
# Install into an explicit staging prefix; never default to a host directory.
set -eu
if [ "$#" -ne 2 ] || [ -z "$2" ] || [ "$2" = / ]; then
    echo "Usage: install.sh BINARY STAGING_PREFIX" >&2
    exit 2
fi
if ! command -v msgfmt >/dev/null; then
    echo "install.sh: msgfmt is required (GNU gettext)" >&2
    exit 1
fi
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
id=io.github.paolo_santucci.Stesura
# po/LINGUAS alone decides which translations are built.
unset LINGUAS
# msgfmt writes here first, so a failed run never leaves a partial file installed.
mkdir -p "$2"
work=$(mktemp -d "$2/.l10n.XXXXXX")
trap 'rm -rf "$work"' EXIT
install -Dm755 "$1" "$2/bin/stesura"
for lang in $(sed 's/#.*//' "$root/po/LINGUAS"); do
    msgfmt -o "$work/stesura.mo" "$root/po/$lang.po"
    install -Dm644 "$work/stesura.mo" "$2/share/locale/$lang/LC_MESSAGES/stesura.mo"
done
msgfmt --desktop --template="$root/data/$id.desktop" -d "$root/po" -o "$work/$id.desktop"
install -Dm644 "$work/$id.desktop" "$2/share/applications/$id.desktop"
msgfmt --xml --template="$root/data/$id.metainfo.xml" -d "$root/po" -o "$work/$id.metainfo.xml"
install -Dm644 "$work/$id.metainfo.xml" "$2/share/metainfo/$id.metainfo.xml"
# Use the current repository artwork without modifying its source.
install -Dm644 "$root/design/icons/stesura.svg" "$2/share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 "$root/design/icons/stesura-symbolic.svg" "$2/share/icons/hicolor/symbolic/apps/$id-symbolic.svg"
# The spelling dictionaries are inside the binary; their licences go with it.
dictionaries=crates/stesura-core/dictionaries
licenses="$2/share/licenses/$id/dictionaries"
install -Dm644 "$root/$dictionaries/README.md" "$licenses/README.md"
install -Dm644 -t "$licenses" "$root/$dictionaries"/licenses/*
# The fonts of the page. Typst and Pango read the same files (data/fonts/README.md).
fonts=data/fonts
install -Dm644 "$root/$fonts/README.md" "$2/share/licenses/$id/fonts/README.md"
for licence in "$root/$fonts"/*/LICENSE.txt; do
    family=$(basename "$(dirname "$licence")")
    install -Dm644 "$licence" "$2/share/licenses/$id/fonts/$family/LICENSE.txt"
    for file in "$root/$fonts/$family"/*.[ot]tf; do
        install -Dm644 -t "$2/share/stesura/fonts/$family" "$file"
    done
done
# The inventory of what the bundle contains, with the texts of each part.
install -Dm644 "$root/LICENSE" "$2/share/licenses/$id/LICENSE"
install -Dm644 -t "$2/share/licenses/$id" "$root"/data/licenses/README.md "$root"/data/licenses/*.txt
