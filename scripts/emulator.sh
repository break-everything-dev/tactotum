#!/usr/bin/env bash
# Starts an Android in this computer to test with, and waits until it is ready. Needs the Android SDK and, unless you
# have an hour to spare, a processor that helps (/dev/kvm).
# Usage: scripts/emulator.sh API[:KIND]   such as 34 for Android 14, or 28:google_apis with the services of Google
#        adb emu kill                     ends it again
set -euo pipefail

api=${1:?which interface level, such as 34}
kind=default
if [[ $api == *:* ]]; then kind=${api#*:} api=${api%%:*}; fi
sdk=${ANDROID_HOME:?Set ANDROID_HOME to where the Android SDK is.}
export PATH=$sdk/cmdline-tools/latest/bin:$sdk/platform-tools:$sdk/emulator:$PATH
image="system-images;android-$api;$kind;x86_64"
name="tactotum$api"
log=${TMPDIR:-/tmp}/$name.log
# Left to themselves, avdmanager and the emulator look in different places.
export ANDROID_AVD_HOME=${ANDROID_AVD_HOME:-$HOME/.android/avd}
mkdir -p "$ANDROID_AVD_HOME"

# It asks before it accepts a licence that you have not accepted yet.
sdkmanager --install emulator platform-tools "$image"
avdmanager list avd --compact | grep -qx "$name" ||
    avdmanager create avd --name "$name" --package "$image" --device pixel_5 <<<no >"$log"

nohup emulator -avd "$name" -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect \
    -camera-back none -camera-front none -memory 3072 -cores "$(nproc)" >>"$log" 2>&1 &
pid=$!

# `adb wait-for-device` would wait for ever if the emulator has ended.
for _ in $(seq 300); do
    kill -0 $pid 2>/dev/null || { echo "The emulator has ended:" >&2; tail -20 "$log" >&2; exit 1; }
    [[ $(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r') == 1 ]] && break
    sleep 1
done
[[ $(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r') == 1 ]] || { echo "It does not start." >&2; exit 1; }
adb shell settings put global hide_error_dialogs 1
# An emulator believes that it has a real keyboard, and some versions then hide the one on the screen.
adb shell settings put secure show_ime_with_hard_keyboard 1
adb shell input keyevent KEYCODE_WAKEUP
adb shell wm dismiss-keyguard
echo "Android $(adb shell getprop ro.build.version.release) is ready."
