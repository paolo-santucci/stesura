#!/bin/sh
# Turn a tested bundle into the signed Flatpak repository of the beta, ready to be served
# as static files, with the .flatpakref that installs from it.
#
# Usage: FLATPAK_GPG_PRIVATE_KEY=<armored key> publish-beta.sh <bundle> <new-site-dir> <site-url>
#
# The repository holds the newest build only. Flatpak compares the commit of an installation
# with the one served here, so an installation of any earlier build finds the update.
set -eu
bundle=$1
site=$2
url=${3%/}
: "${FLATPAK_GPG_PRIVATE_KEY:?the signing key of the beta is not set}"

GNUPGHOME=$(mktemp -d)
export GNUPGHOME
trap 'gpgconf --kill all; rm -rf "$GNUPGHOME"' EXIT
printf '%s\n' "$FLATPAK_GPG_PRIVATE_KEY" | gpg --batch --quiet --import
key=$(gpg --batch --list-secret-keys --with-colons | awk -F: '$1 == "fpr" { print $10; exit }')

mkdir "$site"
ostree init --mode=archive-z2 --repo="$site/repo"
flatpak build-import-bundle --gpg-sign="$key" --no-update-summary "$site/repo" "$bundle"
flatpak build-update-repo --gpg-sign="$key" --title="Stesura Beta" --default-branch=beta "$site/repo"

cat > "$site/stesura-beta.flatpakref" <<REF
[Flatpak Ref]
Name=io.github.paolo_santucci.Stesura
Branch=beta
Title=Stesura Beta
Url=$url/repo/
SuggestRemoteName=stesura-beta
Homepage=https://github.com/paolo-santucci/stesura
RuntimeRepo=https://flathub.org/repo/flathub.flatpakrepo
IsRuntime=false
GPGKey=$(gpg --batch --export "$key" | base64 -w0)
REF
