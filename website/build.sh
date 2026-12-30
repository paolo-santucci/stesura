#!/bin/sh
# Build the site into the folder <destination>, which it replaces, and check it.
#
# Usage: website/build.sh <destination>
set -eu
destination=$(realpath -m "$1")
cd "$(dirname "$0")"
export BUNDLE_PATH=vendor/bundle BUNDLE_DEPLOYMENT=true
bundle install --quiet
JEKYLL_ENV=production bundle exec jekyll build --strict_front_matter --destination "$destination"
python3 check.py "$destination"
