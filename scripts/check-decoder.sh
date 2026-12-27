#!/usr/bin/env bash
# Whether the window decodes films on Fedora, whose OpenH264 is newer than Ubuntu's, and which installs a library of the
# same name that decodes nothing. With that one there have to be single pictures and a command that gets the real one;
# after that command, films. Needs Docker, and Qt's tools in the PATH.
set -euo pipefail
cd "$(dirname "$0")/.."

tests=$(cargo test --locked -p tactotum-window --all-features --lib --no-run --message-format=json |
    python3 -c '
import json, sys
found = [line["executable"] for line in map(json.loads, sys.stdin) if line.get("executable")]
print(found[-1])')
qt=$(qmake -query QT_INSTALL_PREFIX)
docker run --rm --volume "$tests:/window:ro" --volume "$qt:/qt:ro" --env LD_LIBRARY_PATH=/qt/lib \
    --env QT_QPA_PLATFORM=offscreen fedora:latest bash -ec '
    install() { dnf install -y -q "$@" > /tmp/dnf.log 2>&1 || { cat /tmp/dnf.log; exit 1; }; }
    # As on the installation medium. With the repository of Cisco, dnf takes the real one at once.
    install --disablerepo=fedora-cisco-openh264 noopenh264 libglvnd-glx libglvnd-egl libglvnd-opengl fontconfig freetype libxkbcommon \
        libX11 dbus-libs glib2 krb5-libs
    echo "With $(rpm -q noopenh264):"
    /window --ignored --nocapture --exact moving::decode::tests::the_stand_in_of_fedora_is_no_decoder | tee /tmp/said
    grep -q "1 passed" /tmp/said
    command=$(sed -nE "s/.*“sudo (.*)”.*/\1/p" /tmp/said)
    echo "Now what it says: $command"
    $command -y
    ! rpm -q noopenh264
    echo "With $(rpm -q openh264):"
    /window --ignored --skip fedora | tee /tmp/said
    grep -qE "[1-9][0-9]* passed" /tmp/said'
