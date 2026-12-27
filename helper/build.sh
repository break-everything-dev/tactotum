#!/usr/bin/env bash
# Builds the helper into the file that is part of the repository. The same sources always give the same file.
# Usage: helper/build.sh           writes crates/device/assets/tactotum-helper.jar
#        helper/build.sh --check   fails if that file is not what the sources give
set -euo pipefail
cd "$(dirname "$0")"

readonly PLATFORM=android-36 TOOLS=36.0.0
readonly KEPT=../crates/device/assets/tactotum-helper.jar

sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}
[[ -n $sdk ]] || { echo "Set ANDROID_HOME to where the Android SDK is." >&2; exit 1; }
library=$sdk/platforms/$PLATFORM/android.jar
d8=$sdk/build-tools/$TOOLS/lib/d8.jar
for needed in "$library" "$d8"; do
    [[ -f $needed ]] || {
        echo "Missing: $needed" >&2
        echo "Get it with: sdkmanager 'platforms;$PLATFORM' 'build-tools;$TOOLS'" >&2
        exit 1
    }
done

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export LC_ALL=C

mapfile -t stubs < <(find stubs -name '*.java' | sort)
mapfile -t sources < <(find src -name '*.java' | sort)
java_options=(-encoding UTF-8 --release 11 '-g:source,lines' -proc:none)
mkdir "$work/stubs" "$work/classes"
javac "${java_options[@]}" -cp "$library" -d "$work/stubs" "${stubs[@]}"
# The stubs stand before the library: they describe what the phone has and the library keeps quiet about.
javac "${java_options[@]}" -Xlint:all,-options,-deprecation,-classfile,-serial -Werror \
    -cp "$work/stubs:$library" -d "$work/classes" "${sources[@]}"

mapfile -t classes < <(find "$work/classes" -name '*.class' | sort)
java -cp "$d8" com.android.tools.r8.D8 --release --min-api 28 \
    --lib "$library" --classpath "$work/stubs" --output "$work" "${classes[@]}"
# Not compressed, because every computer compresses a little differently.
jar --create --file "$work/helper.jar" --no-manifest --no-compress --date 1980-01-01T00:00:02Z -C "$work" classes.dex

if [[ ${1:-} == --check ]]; then
    cmp "$work/helper.jar" "$KEPT" || { echo "The helper has changed: run helper/build.sh and commit the file." >&2; exit 1; }
    echo "The helper is up to date."
else
    mkdir -p "$(dirname "$KEPT")"
    cp "$work/helper.jar" "$KEPT"
    echo "$(stat -c %s "$KEPT") bytes, SHA-256 $(sha256sum "$KEPT" | cut -d' ' -f1)"
fi
