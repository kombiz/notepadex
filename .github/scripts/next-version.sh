#!/usr/bin/env bash
# Prints the version of the next automatic release (a push to main).
#
#   .github/scripts/next-version.sh [newest release tag]
#
# The version in Cargo.toml is the floor: when it is above the newest release
# tag (someone bumped it on purpose, for a new minor or major version), it is
# used as it is. Otherwise the newest v<major>.<minor>.<patch> tag gets its
# patch number raised by one. Pre-release tags (with a hyphen) are ignored.
set -euo pipefail

cargo_version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\([0-9]*\.[0-9]*\.[0-9]*\)".*/\1/p' Cargo.toml | head -n 1)
if [ -z "$cargo_version" ]; then
  echo "error: no version under [workspace.package] in Cargo.toml" >&2
  exit 1
fi

# Fork: it has no tags. Its builds are newer than upstream's newest release,
# which CI names, because it tests upgrading that same one.
tags=${1:-$(git ls-remote --tags --refs https://github.com/iairu/notepadex 'v*' | sed 's#.*refs/tags/##')}
latest=$(sed 's/^v//' <<<"$tags" | grep -E '^[0-9]+\.[0-9]+\.[0-9]+$' | sort -V | tail -n 1 || true)

if [ -z "$latest" ]; then
  echo "error: no release of upstream found" >&2
  exit 1
elif [ "$(printf '%s\n%s\n' "$latest" "$cargo_version" | sort -V | tail -n 1)" = "$cargo_version" ] &&
  [ "$cargo_version" != "$latest" ]; then
  echo "$cargo_version"
else
  IFS=. read -r major minor patch <<<"$latest"
  echo "$major.$minor.$((patch + 1))"
fi
