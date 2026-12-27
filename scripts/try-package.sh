#!/usr/bin/env bash
# Unpacks the archive in dist/ and sees whether it is complete, installs, runs, renews itself and goes again without a
# trace. Everything happens in a home folder that is thrown away.
set -euo pipefail
cd "$(dirname "$0")/.."
shopt -s nullglob
fail() { printf '%s\n' "$@" >&2; exit 1; }

dist=$PWD/dist
archives=("$dist"/*.tar.gz)
archive=${archives[0]:?There is no archive in dist/. Run scripts/package.sh first.}
system=$(sed -n 's/^PRETTY_NAME=//p' /etc/os-release | tr -d '"')
echo "$system: $(basename "$archive"), $(($(stat -c %s "$archive") / 1000000)) MB"
work=$(mktemp -d)
leave() {
    code=$?
    if [[ $code != 0 ]]; then tail -n 40 "$work"/*.log "$work"/home/.local/state/tactotum/*.log </dev/null || true; fi
    jobs -p | xargs -r kill 2>/dev/null || true
    rm -rf "$work"
    exit "$code"
}
trap leave EXIT
tar xzf "$archive" -C "$work"
cd "$work"/tactotum-*
package=$PWD

# Every licence that is named is there, and nothing is there that is not named.
licences=lib/tactotum/licences
tr '`' '\n' < $licences/THIRD-PARTY.md | grep -xE '[A-Za-z0-9.-]+\.txt' | sort -u > "$work/named"
echo THIRD-PARTY.md >> "$work/named"
while read -r licence; do
    [[ -s "$licences/$licence" ]] || fail "The licence $licence is missing."
done < "$work/named"
unnamed=$(find $licences -type f -printf '%P\n' | grep -vxFf "$work/named" || true)
[[ -z $unnamed ]] || fail "These licences are not mentioned in THIRD-PARTY.md: $unnamed"
! grep -n '@' $licences/THIRD-PARTY.md || fail "The list of parts is not filled in."
grep -q tokio $licences/crates.txt || fail "The crates are missing."

known='install\.sh|START-HERE\.txt|bin/tactotum(-window)?|lib/tactotum/(tactotum|tactotum-window|qt\.conf)'
known+='|lib/tactotum/licences/[A-Za-z0-9.-]+\.(txt|md)'
known+='|lib/tactotum/qt/lib/lib(Qt6(Core|DBus|Gui|Network|OpenGL|Widgets|Qml|QmlMeta|QmlModels|QmlWorkerScript|Quick'
known+='|QuickTemplates2|LabsPlatform|Svg|XcbQpa|WaylandClient|WlShellIntegration)\.so\.6|icu(data|i18n|uc)\.so\.[0-9]+'
known+='|xcb-(cursor|icccm|image|keysyms|render-util|util)\.so\.[0-9]+)'
known+='|lib/tactotum/qt/plugins/(platforms/libq(wayland|xcb|offscreen)|imageformats/libqjpeg'
known+='|(platforminputcontexts|wayland-[a-z-]+|xcbglintegrations)/lib[a-z0-9-]+)\.so'
known+='|lib/tactotum/qt/qml/(QML|Qt/labs/platform|QtQml(/Models|/WorkerScript)?|QtQuick(/Window|/Templates)?)/(qmldir|lib[a-z0-9]+\.so)'
known+='|share/applications/tactotum\.desktop|share/icons/hicolor/([0-9]+x[0-9]+|scalable)/apps/tactotum\.(png|svg)'
known+='|share/man/man1/tactotum[a-z-]*\.1|share/bash-completion/completions/tactotum'
known+='|share/zsh/site-functions/_tactotum|share/fish/vendor_completions\.d/tactotum\.fish'
strange=$(find . ! -type d -printf '%P\n' | grep -vxE "$known" || true)
[[ -z $strange ]] || fail "Nobody has said what this is:" "$strange"
# The programs say nothing about the computer on which they were built.
for program in tactotum tactotum-window; do
    ! grep -aoE '/(home|root|Users)/[A-Za-z0-9._-]+/[A-Za-z0-9._/-]+' lib/tactotum/$program | sort -u | head -3 | grep . ||
        fail "$program holds paths of the computer that built it."
done

# A user of whom nothing is known, and no Qt that could hide that something is missing.
unset QT_PLUGIN_PATH QML2_IMPORT_PATH QT_ROOT_DIR LD_LIBRARY_PATH TACTOTUM_HOME DBUS_SESSION_BUS_ADDRESS WAYLAND_DISPLAY \
    DISPLAY XDG_CONFIG_HOME XDG_DATA_HOME XDG_STATE_HOME XDG_CACHE_HOME
PATH=$(echo "$PATH" | tr ':' '\n' | grep -viE '/qt/|/\.local/bin' | paste -sd:)
export HOME="$work/home" XDG_RUNTIME_DIR="$work/run" QT_QPA_PLATFORM=offscreen PATH
# These folders every desktop has, and they are not ours to delete.
mkdir -p "$HOME"/.local/{share/applications,state} "$HOME/.config/autostart" && mkdir -m 700 "$XDG_RUNTIME_DIR"
echo mine > "$HOME/.local/share/applications/other.desktop"
(cd "$HOME" && find . | sort) > "$work/before"

missing=$(find lib -type f \( -name '*.so*' -o -name 'tactotum*' \) -print0 | xargs -0 ldd 2>&1 |
    grep -E 'not found|not a dynamic|error while' | sort -u || true)
[[ -z $missing ]] || fail "Something is missing on this system:" "$missing"

./install.sh --no-service
list=$HOME/.local/lib/tactotum/installed.txt
cp "$list" "$work/first"
while read -r made; do [[ -e $made ]] || fail "It says that it has made $made, but it is not there."; done < "$list"
export PATH="$HOME/.local/bin:$PATH"
cd /
tactotum --version
grep -q "^Exec=\"$HOME/.local/lib/tactotum/tactotum-window\"$" "$HOME/.local/share/applications/tactotum.desktop"
if command -v desktop-file-validate > /dev/null; then
    desktop-file-validate "$HOME/.local/share/applications/tactotum.desktop"
fi
grep -q doctor "$HOME/.local/share/man/man1/tactotum.1"
# There is no phone and no model, and it says so. That it can say so means that the service runs.
if tactotum doctor > "$work/doctor.log"; then fail "It is content without a phone."; fi
grep -q 'The service runs' "$work/doctor.log"

# The window comes up and is still there after a while, without a word of complaint.
look() { # how it draws, and what the log is called
    QT_QPA_PLATFORM=$1 tactotum-window > "$work/window-$1.log" 2>&1 &
    window=$!
    sleep 8
    kill -0 $window 2>/dev/null || fail "The window has ended by itself ($1)."
    # There is no bus of a desktop here, so nobody takes the icon.
    if grep -vE 'SystemTrayIcon|StatusNotifierItem|native Menu|D-Bus|dbus|XDG_RUNTIME_DIR' "$work/window-$1.log" |
        grep -iE 'error|not installed|cannot|could not|failed'; then
        fail "Qt has complained ($1)."
    fi
}
# With a real screen of either kind, where there is somebody to make one.
if command -v Xvfb > /dev/null; then
    Xvfb :87 -screen 0 1280x900x24 > "$work/xvfb.log" 2>&1 & screen=$!
    sleep 2
    DISPLAY=:87 look xcb
    if command -v import > /dev/null; then DISPLAY=:87 import -window root "$dist/first-start.png"; fi
    kill $window $screen
fi
if command -v weston > /dev/null; then
    weston --backend=headless-backend.so --socket=wayland-87 --idle-time=0 > "$work/weston.log" 2>&1 & screen=$!
    sleep 2
    WAYLAND_DISPLAY=wayland-87 look wayland
    kill $window $screen
fi
look offscreen

# A newer version takes the place of an older one, while that is running.
echo old > "$HOME/.local/lib/tactotum/was-in-the-old-version" && echo "$HOME/.local/lib/tactotum/was-in-the-old-version" >> "$list"
"$package/install.sh" --no-service > "$work/again.log"
[[ ! -e $HOME/.local/lib/tactotum/was-in-the-old-version ]] || fail "Something of the older version is still there."
diff "$work/first" "$list"
tactotum service status

# And it goes, with everything, while the window is open and would rather start the service again.
kill -0 $window || fail "The window did not survive the newer version."
echo '[Desktop Entry]' > "$HOME/.config/autostart/tactotum.desktop" # The window makes it if somebody wants that.
tactotum uninstall --yes
sleep 1
! kill -0 $window 2>/dev/null || fail "The window is still open."
if left=$(pgrep -u "$(id -u)" -x tactotum -d ,); then ps -o pid,ppid,stat,etime,args -p "$left"; fail "Something still runs."; fi
# adb keeps its key where others look for it as well, which `uninstall` says.
(cd "$HOME" && find . | grep -vE '^\./\.android|^\./\.cache(/fontconfig.*|/qt.*|/mesa.*)?$' | sort) > "$work/after"
diff "$work/before" "$work/after" || fail "Something was left behind."
echo "The package works."
