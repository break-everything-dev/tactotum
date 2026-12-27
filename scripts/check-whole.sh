#!/usr/bin/env bash
# The whole way, with the package from dist/, a real Android and a real model, as its owner would use it: installing,
# wishes, tasks, a schedule, money, an assistant, uninstalling. What came of it is looked up on the phone itself.
# Usage: scripts/check-whole.sh MODEL [PARTS]     PARTS such as "bcg" of a to i, see scripts/whole/check.py
#
# Only for a computer that is thrown away afterwards, such as one of CI: it installs and uninstalls Tactotum for the
# user who runs it, opens a keyring, and sets a PIN on the phone. Needs an emulator that is running (scripts/emulator.sh),
# Ubuntu with systemd, gnome-keyring, libsecret-tools, python3-dbus, python3-gi and ffmpeg.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/ollama.sh

[[ -n ${CI:-} ]] || { echo "This would delete your own tasks at the end. It is only for computers of CI." >&2; exit 1; }
model=${1:?which model, such as qwen3.5:4b}
OUT=${OUT:-$PWD/whole}
mkdir -p "$OUT"
export OUT
# With how long each answer took.
export OLLAMA_LOG=${TACTOTUM_OLLAMA:-$PWD/target/ollama}/serve.log
shopt -s nullglob
archives=("$PWD"/dist/*.tar.gz)
archive=${archives[0]:?There is no archive in dist/. Run scripts/package.sh first.}
(cd dist && sha256sum --check --quiet ./*.sha256)
work=$(mktemp -d)
tar xzf "$archive" -C "$work"

# The session of a user who has logged in, though nobody has.
sudo loginctl enable-linger "$USER"
XDG_RUNTIME_DIR=/run/user/$(id -u)
DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/bus
export XDG_RUNTIME_DIR DBUS_SESSION_BUS_ADDRESS
for _ in {1..100}; do
    if busctl --user status >/dev/null 2>&1; then break; fi
    sleep 0.2
done
busctl --user status >/dev/null
# So that one can see afterwards why something was done.
systemctl --user set-environment TACTOTUM_LOG=debug
# A keyring that is open, as it is after logging in, and somebody who shows notices.
printf 'only for this test' | gnome-keyring-daemon --unlock --components=secrets >/dev/null
/usr/bin/python3 scripts/whole/notices.py "$OUT/notices.jsonl" 2>"$OUT/notices.log" &
notices=$!
# Where a distribution has it: the service does not know the PATH of this shell.
command -v adb >/dev/null || PATH=$ANDROID_HOME/platform-tools:$PATH
[[ -x /usr/bin/adb ]] || sudo ln -s "$(command -v adb)" /usr/bin/adb

leave() {
    kill "$notices" 2>/dev/null || true
    stop_ollama
    rm -rf "$work"
}
trap leave EXIT
start_ollama "$model" 127.0.0.1:11434
PATH="$HOME/.local/bin:$PATH" python3 scripts/whole/check.py "$work"/tactotum-* "$model" "${2:-}" 2>&1 | tee "$OUT/check.log"
