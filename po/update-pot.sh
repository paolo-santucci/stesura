#!/bin/sh
# Regenerate po/stesura.pot from po/POTFILES.in and merge it into every catalog
# listed in po/LINGUAS. Needs GNU gettext (xgettext, msgmerge).
set -eu

cd "$(dirname "$0")/.."

for tool in xgettext msgmerge; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "update-pot.sh: required tool not found: $tool" >&2
        exit 1
    fi
done

# xgettext parses Rust natively from 0.24; older releases read it as C.
version=$(xgettext --version | sed -n '1s/.* //p')
major=${version%%.*}
rest=${version#*.}
minor=${rest%%.*}
if [ "$major" -gt 0 ] || [ "$minor" -ge 24 ]; then
    rust_language=Rust
else
    rust_language=C
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
grep '\.rs$' po/POTFILES.in >"$work/rust"
grep -v -e '^#' -e '\.rs$' po/POTFILES.in >"$work/data"

# --location keeps file names only, so moved lines do not stale the template.
# --force-po writes the template even when the sources hold no message yet.
xgettext --files-from="$work/rust" --output="$work/stesura.pot" --force-po \
    --language="$rust_language" --from-code=UTF-8 --add-location=file \
    --package-name=stesura \
    --keyword=translatable --keyword=gettext --keyword=ngettext:1,2 --keyword=pgettext:1c,2
# Desktop and AppStream templates are recognised by their file names, so this run
# names no language and keeps the default keywords of those formats.
xgettext --files-from="$work/data" --output="$work/stesura.pot" --join-existing \
    --from-code=UTF-8 --add-location=file --package-name=stesura

mv "$work/stesura.pot" po/stesura.pot

while read -r language; do
    msgmerge --update --backup=none --add-location=file "po/$language.po" po/stesura.pot
done <po/LINGUAS
