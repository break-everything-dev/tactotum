#!/usr/bin/env bash
# Runs scripts/try-package.sh in containers with other systems. Needs Docker, and the archive in dist/.
# Usage: scripts/try-everywhere.sh [part of the name of an image]
set -euo pipefail
cd "$(dirname "$0")/.."

# What is on every desktop of these systems anyway, whether it is KDE's or GNOME's: letters, OpenGL, the libraries of
# Wayland and X11. `xcb-util-cursor` and its like are left out, since they are not on all of them.
packages() {
    case $1 in
        fedora*) echo "dnf install -y -q --setopt=install_weak_deps=False diffutils findutils tar gzip procps-ng \
            which util-linux fontconfig freetype dejavu-sans-fonts libglvnd-glx libglvnd-egl libglvnd-opengl libxkbcommon \
            libxkbcommon-x11 libwayland-client libwayland-cursor libwayland-egl libX11-xcb dbus-libs glib2 krb5-libs \
            libdrm android-tools" ;;
        ubuntu* | debian*) echo "apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
            --no-install-recommends procps libfontconfig1 libfreetype6 fonts-dejavu-core libgl1 libegl1 libopengl0 \
            libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libwayland-cursor0 libwayland-egl1 libx11-xcb1 \
            libxcb-glx0 libxcb-randr0 libxcb-shape0 libxcb-shm0 libxcb-sync1 libxcb-xfixes0 libxcb-xkb1 \
            libxcb-render0 libdbus-1-3 libglib2.0-0 libgssapi-krb5-2 libdrm2 adb" ;;
        opensuse*) echo "zypper --non-interactive install --no-recommends diffutils findutils tar gzip procps which \
            util-linux shadow fontconfig dejavu-fonts libfreetype6 libglvnd libxkbcommon0 libxkbcommon-x11-0 \
            libwayland-client0 libwayland-cursor0 libwayland-egl1 libX11-xcb1 libxcb-glx0 libxcb-randr0 libxcb-shape0 \
            libxcb-shm0 libxcb-sync1 libxcb-xfixes0 libxcb-xkb1 libxcb-render0 libdbus-1-3 libgthread-2_0-0 krb5 \
            libdrm2 android-tools" ;;
        archlinux*) echo "pacman -Syu --noconfirm --needed diffutils procps-ng which fontconfig freetype2 ttf-dejavu \
            libglvnd libxkbcommon libxkbcommon-x11 wayland libx11 libxcb dbus glib2 krb5 libdrm android-tools" ;;
    esac
}

bad=()
for image in fedora:latest ubuntu:22.04 ubuntu:latest debian:stable opensuse/leap:16.0 opensuse/tumbleweed archlinux:latest; do
    [[ $image == *"${1:-}"* ]] || continue
    echo "::group::$image"
    # Somebody has to bury the processes that have ended, as the first one of every real system does.
    docker run --rm --init --volume "$PWD:/tactotum:ro" "$image" bash -ec "
        { $(packages "$image"); } > /tmp/packages.log 2>&1 || { tail -30 /tmp/packages.log; exit 1; }
        useradd --create-home ada
        su ada -s /bin/bash -c /tactotum/scripts/try-package.sh" || bad+=("$image")
    echo "::endgroup::"
done
((${#bad[@]} == 0)) || { echo "It does not work on ${bad[*]}." >&2; exit 1; }
echo "It works everywhere."
