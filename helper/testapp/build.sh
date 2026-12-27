#!/usr/bin/env bash
# Builds the app that we test with. Usage: helper/testapp/build.sh OUTPUT.apk [PACKAGE NAME]
# With a package and a name of its own, it does not open links that ask for money, for which the guard would suspect it.
# So only that package, or only what is on the screen, can give it away.
set -euo pipefail
output=$(realpath -m "${1:?where to put it}")
cd "$(dirname "$0")"
sdk=${ANDROID_HOME:?Set ANDROID_HOME to where the Android SDK is.}
library=$sdk/platforms/android-36/android.jar
tools=$sdk/build-tools/36.0.0

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
"$tools/aapt2" compile --dir res -o "$work/res.zip"
manifest=$work/AndroidManifest.xml
cp AndroidManifest.xml "$manifest"
other=()
if [[ -n ${2:-} ]]; then
    other=(--rename-manifest-package "$2")
    sed -i "s/android:label=\"Playground\"/android:label=\"${3:?a name}\"/; /<!-- The guard/,/<.activity>/d" "$manifest"
fi
"$tools/aapt2" link -I "$library" --manifest "$manifest" "${other[@]}" --java "$work/gen" -o "$work/app.apk" "$work/res.zip"
mkdir "$work/classes"
find src "$work/gen" -name '*.java' -print0 |
    xargs -0 javac -encoding UTF-8 --release 11 -nowarn -cp "$library" -d "$work/classes"
find "$work/classes" -name '*.class' -print0 |
    xargs -0 java -cp "$tools/lib/d8.jar" com.android.tools.r8.D8 --min-api 28 --lib "$library" --output "$work"
(cd "$work" && zip -q app.apk classes.dex)
"$tools/zipalign" 4 "$work/app.apk" "$work/aligned.apk"
# A key for this one time: the app is thrown away after the test.
keytool -genkeypair -keystore "$work/key.p12" -storepass playground -alias playground -keyalg RSA -keysize 2048 \
    -validity 30 -dname "CN=Playground" 2>/dev/null
"$tools/apksigner" sign --ks "$work/key.p12" --ks-pass pass:playground --out "$output" "$work/aligned.apk"
