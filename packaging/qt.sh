#!/usr/bin/env bash
# Puts the parts of Qt that the window needs beside the program: qt.sh FOLDER
set -euo pipefail
cd "$(dirname "$0")/.."
export LC_ALL=C.UTF-8 # Qt's tools complain otherwise.
out=$(realpath "$1")
qt=$(qmake -query QT_INSTALL_PREFIX)
libexec=$(qmake -query QT_INSTALL_LIBEXECS)
mkdir -p "$out/qt/lib" "$out/qt/plugins" "$out/qt/qml"

# Both ways to a screen. Nearly every desktop speaks Wayland by now, but one that does not (Xfce, Cinnamon, and every
# session "on Xorg") would show nothing at all without the other plug-in, which takes two megabytes. Qt itself picks
# the right one. The one without a screen is for try-package.sh and for doctors.
# Pictures of the steps are JPEG. The methods of input are for everybody who writes with more than one keyboard.
for plugin in platforms/libqwayland.so platforms/libqxcb.so platforms/libqoffscreen.so \
    wayland-graphics-integration-client wayland-shell-integration wayland-decoration-client xcbglintegrations \
    imageformats/libqjpeg.so platforminputcontexts; do
    mkdir -p "$out/qt/plugins/$(dirname "$plugin")"
    cp -r "$qt/plugins/$plugin" "$out/qt/plugins/$(dirname "$plugin")/"
done
# A keyboard on the screen, for which we do not bring what it needs.
rm -f "$out/qt/plugins/platforminputcontexts/libqtvirtualkeyboardplugin.so"

# The QML modules that our files import, and those that they import in turn.
"$libexec/qmlimportscanner" -rootPath crates/window/qml -importPath "$qt/qml" |
    python3 -c '
import json, sys
for module in json.load(sys.stdin):
    if module.get("type") == "module" and module.get("path"):
        print(module["path"])' | sort -u | while read -r folder; do
    place="$out/qt/qml/${folder#"$qt/qml/"}"
    mkdir -p "$place"
    find "$folder" -maxdepth 1 -type f ! -name '*.qmltypes' -exec cp {} "$place/" \;
done

# The libraries that all of these need. Qt's own and ICU, and the small helpers of xcb, which many desktops do not
# install by themselves any more. Everything else is part of every desktop.
helpers='libxcb-(cursor|icccm|image|keysyms|render-util|util)\.so'
for _ in 1 2 3; do
    find "$out" -type f \( -name '*.so*' -o -name tactotum-window \) -print0 |
        LD_LIBRARY_PATH="$qt/lib:$out/qt/lib" xargs -0 ldd 2>/dev/null |
        sed -nE "s#.* => ($qt/lib/[^ ]*|/[^ ]*/${helpers}[^ ]*) .*#\1#p" | sort -u | while read -r library; do
        [[ -e $out/qt/lib/${library##*/} ]] || cp -L "$library" "$out/qt/lib/"
    done
done

printf '[Paths]\nPrefix = qt\nLibraries = lib\nPlugins = plugins\nQmlImports = qml\n' > "$out/qt.conf"
# shellcheck disable=SC2016 # The loader of programs replaces it, not the shell.
patchelf --set-rpath '$ORIGIN/qt/lib' "$out/tactotum-window"
# The helpers of xcb need each other, and the system does not look here for them.
for library in "$out"/qt/lib/libxcb-*; do
    # shellcheck disable=SC2016
    if [[ -e $library ]]; then patchelf --set-rpath '$ORIGIN' "$library"; fi
done
