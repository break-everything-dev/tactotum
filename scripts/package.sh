#!/usr/bin/env bash
# Makes the archive that people download, in dist/: the programs, Qt, install.sh and every licence.
# Its folders are those of ~/.local, where install.sh puts them.
#
# Needs Qt's tools in the PATH, cargo-about and patchelf, and a Debian or Ubuntu: the older it is, the older are the
# systems on which the programs run.
set -euo pipefail
cd "$(dirname "$0")/.."
export LC_ALL=C.UTF-8

version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
name="tactotum-$version-linux-x86_64"
out="dist/$name"
rm -rf "$out"
program="$out/lib/tactotum" share="$out/share"
mkdir -p "$out/bin" "$program/licences" "$share/man/man1" "$share/applications" \
    "$share"/{bash-completion/completions,zsh/site-functions,fish/vendor_completions.d}

# Where this computer keeps the sources is nobody's business, but the compiler writes it into the programs.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$PWD=/tactotum"$'\x1f'"--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
# Qt's headers name themselves in what they say when something is wrong.
maps="-ffile-prefix-map=$PWD=/tactotum -ffile-prefix-map=$(qmake -query QT_INSTALL_PREFIX)=/qt"
export CFLAGS="$maps" CXXFLAGS="$maps"
cargo build --release --locked -p tactotum -p tactotum-window
target=${CARGO_TARGET_DIR:-target}/release
cp "$target/tactotum" "$target/tactotum-window" "$program/"
ln -s ../lib/tactotum/tactotum ../lib/tactotum/tactotum-window "$out/bin/"
packaging/qt.sh "$program"

cp packaging/tactotum.desktop "$share/applications/"
for picture in crates/window/assets/tactotum-*.png; do
    size=${picture##*-} size=${size%.png}
    mkdir -p "$share/icons/hicolor/${size}x$size/apps"
    cp "$picture" "$share/icons/hicolor/${size}x$size/apps/tactotum.png"
done
mkdir -p "$share/icons/hicolor/scalable/apps"
cp crates/window/assets/tactotum.svg "$share/icons/hicolor/scalable/apps/"
"$program/tactotum" manual "$share/man/man1"
"$program/tactotum" completions bash > "$share/bash-completion/completions/tactotum"
"$program/tactotum" completions zsh > "$share/zsh/site-functions/_tactotum"
"$program/tactotum" completions fish > "$share/fish/vendor_completions.d/tactotum.fish"

licences=$program/licences
cp LICENSE "$licences/LICENSE.txt"
cp packaging/licences/* packaging/icu.txt "$licences/"
qt=$(qmake -query QT_VERSION)
[[ -e "packaging/qt/$qt.txt" ]] || { echo "Whose code is in Qt $qt? Run scripts/qt-notices.py $qt first." >&2; exit 1; }
cp "packaging/qt/$qt.txt" "$licences/qt.txt"
icu=$(basename "$program"/qt/lib/libicuuc.so.*) icu=${icu##*.}
grep -q "^ICU $icu" packaging/icu.txt || { echo "packaging/icu.txt is about another version than ICU $icu." >&2; exit 1; }
for library in "$program"/qt/lib/libxcb-*; do
    package=$(dpkg-query --search "*/${library##*/}" | cut -d: -f1 | head -1)
    printf '%s\n\n' "$package $(dpkg-query --show --showformat '${Version}' "$package")"
    cat "/usr/share/doc/$package/copyright"
    printf '\n%s\n\n' "================================================================================"
done > "$licences/xcb.txt"
cp crates/device/assets/scrcpy/LICENSE "$licences/scrcpy.txt"
scrcpy=$(sed -n 's/^readonly VERSION=//p' scripts/fetch-scrcpy.sh)
cat crates/window/assets/fonts/LICENCE-* > "$licences/window.txt"
cargo about generate --workspace --locked packaging/crates.hbs --output-file "$licences/crates.txt"
sed "s/@QT@/$qt/g; s/@ICU@/$icu/g; s/@SCRCPY@/$scrcpy/g" packaging/THIRD-PARTY.md > "$licences/THIRD-PARTY.md"

cp packaging/START-HERE.txt packaging/install.sh "$out/"
cd dist
tar --sort=name --owner=0 --group=0 --numeric-owner -czf "$name.tar.gz" "$name"
sha256sum "$name.tar.gz" | tee "$name.tar.gz.sha256"
