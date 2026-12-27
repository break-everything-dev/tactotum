#!/usr/bin/env bash
# Fetches scrcpy's server, which is part of this repository, and checks that it is the file that we expect.
# Usage: scripts/fetch-scrcpy.sh           fetches it if it is not there, or not the right one
#        scripts/fetch-scrcpy.sh --check   only looks
# For a new version, change the two values below and the version in crates/device/src/scrcpy.rs.
set -euo pipefail
cd "$(dirname "$0")/.."

readonly VERSION=5.2
readonly SHA256=24c077cb675b72adfa759e9d46a561585201a999fba172e196de85c71aae7e56
readonly FILE=crates/device/assets/scrcpy/scrcpy-server

is_right() { echo "$SHA256  $FILE" | sha256sum --check --status 2>/dev/null; }

if ! is_right; then
    [[ ${1:-} != --check ]] || { echo "$FILE is not scrcpy's server $VERSION" >&2; exit 1; }
    curl --fail --location --silent --show-error --output "$FILE" \
        "https://github.com/Genymobile/scrcpy/releases/download/v$VERSION/scrcpy-server-v$VERSION"
    is_right || { rm "$FILE"; echo "what was fetched is not scrcpy's server $VERSION" >&2; exit 1; }
fi
grep -q "const VERSION: &str = \"$VERSION\";" crates/device/src/scrcpy.rs || {
    echo "crates/device/src/scrcpy.rs speaks to another version" >&2
    exit 1
}
echo "scrcpy's server $VERSION is there."
