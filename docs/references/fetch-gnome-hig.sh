#!/bin/sh
# Fetch the GNOME HIG source at the commit pinned in gnome-hig.md into
# docs/references/gnome-hig/ (ignored by git). The HIG declares no license,
# so its text is read locally and never committed. See gnome-hig.md.
set -eu

repo='https://gitlab.gnome.org/Teams/Design/hig-www.git'
commit='97028eac37922e787cad5796215f7e986451883a'
target="$(dirname "$0")/gnome-hig"

if [ ! -d "$target/.git" ]; then
    git init --quiet "$target"
    git -C "$target" remote add origin "$repo"
fi
git -C "$target" fetch --quiet --depth 1 origin "$commit"
git -C "$target" checkout --quiet --detach FETCH_HEAD
echo "GNOME HIG at $commit is in $target/source"
