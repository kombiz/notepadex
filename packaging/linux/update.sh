#!/usr/bin/env bash
# Builds the newest `main` of this fork and installs it for the current user
# (install.sh), together with this script as `notepadex-update`:
#
#   packaging/linux/update.sh             (the first time, from any checkout)
#   notepadex-update                      (from then on)
#
# The source and the build stay in ~/.cache/notepadex-build, so that the next
# update compiles only what changed. Settings and sessions are not touched.
set -euo pipefail

src="${XDG_CACHE_HOME:-$HOME/.cache}/notepadex-build"
prefix="${PREFIX:-$HOME/.local}"

if [ ! -d "$src/.git" ]; then
  git clone -q --depth 1 --branch main https://github.com/kombiz/notepadex.git "$src"
fi
cd "$src"
git fetch -q --depth 1 origin main
git reset -q --hard FETCH_HEAD
# first, so that a build that needs a newer version of this script gets it
install -Dm755 packaging/linux/update.sh "$prefix/bin/notepadex-update"
# for ? > About NotepadEX
NOTEPADEX_BUILD=$(git log -1 --abbrev=8 --format='%h, %cs')
export NOTEPADEX_BUILD
echo "Building main at $NOTEPADEX_BUILD"

# The distribution's own AWS-LC would have to stay the same version.
AWS_LC_SYS_USE_SYSTEM=0 cargo build --release --locked -p notepadex --target-dir target
packaging/linux/install.sh
echo "Restart NotepadEX to use it."
