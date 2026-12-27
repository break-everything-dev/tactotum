#!/usr/bin/env bash
# Does real things on a real Android: builds our test app, puts it on the phone, runs the tests, removes it again.
# Uses the phone that `adb` finds, or the one in ANDROID_SERIAL. Use an emulator or a phone to spare: the tests open
# apps, lock the phone and set a PIN for a while.
# Usage: scripts/check-phone.sh [part of the name of a test]
set -euo pipefail
cd "$(dirname "$0")/.."

app=$(mktemp -d)
cleanup() {
    rm -rf "$app"
    adb uninstall dev.tactotum.testapp >/dev/null 2>&1 || true
}
trap cleanup EXIT

adb wait-for-device
helper/testapp/build.sh "$app/playground.apk"
adb uninstall dev.tactotum.testapp >/dev/null 2>&1 || true # It is signed anew each time.
adb install "$app/playground.apk" >/dev/null
# The tests share one screen, so they run one after the other.
cargo test -p tactotum-device --test phone --test person --test lock --test film --locked --no-fail-fast -- --ignored --nocapture --test-threads=1 "$@"

left=$(adb shell 'ls /data/local/tmp | grep tactotum || true')
[[ -z $left ]] || { echo "Left behind on the phone: $left" >&2; exit 1; }
echo "All good on Android $(adb shell getprop ro.build.version.release)."
