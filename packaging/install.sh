#!/bin/sh
# Puts Tactotum into ~/.local for the user who runs this, or a newer version in the place of an older one.
# Usage: ./install.sh                asks whether the service should start whenever you log in
#        ./install.sh --service      it should
#        ./install.sh --no-service   it should not
# `tactotum uninstall` removes everything again: it goes by the list that this writes.
set -eu

service=ask
case "${1:-}" in
    --service) service=yes ;;
    --no-service) service=no ;;
    '') ;;
    *) sed -n '2,6s/^# \{0,1\}//p' "$0"; exit 2 ;;
esac
stop() { printf '%s\n' "$@" >&2; exit 1; }

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
[ "$(id -u)" != 0 ] || [ -z "${SUDO_USER:-}" ] || stop "Please run this without sudo. It is for your user alone."
[ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] || stop "This package is for Linux on x86-64."
new=$("$here/bin/tactotum" --version) ||
    stop "The program does not run here. It needs the GNU C library 2.35 or newer, as in Ubuntu 22.04 or Fedora 36."

home=${HOME:?There is no home folder.}
case "$home" in
    *[\"\\\`\$%\&\|]* | *"
"*) stop "There is a sign in $home with which a desktop cannot start programs." ;;
esac
share=${XDG_DATA_HOME:-$home/.local/share}
bin=$home/.local/bin
program=$home/.local/lib/tactotum
list=$program/installed.txt

# Somebody else's program of this name is not ours to replace.
for name in tactotum tactotum-window; do
    if [ -e "$bin/$name" ] || [ -L "$bin/$name" ]; then
        [ "$(readlink "$bin/$name")" = "../lib/tactotum/$name" ] ||
            stop "There is another program at $bin/$name. Move it away first."
    fi
done
[ ! -e "$program" ] || [ -e "$list" ] || stop "There is something else in $program. Move it away first."

# An older version first ends in peace.
was_running=no
if [ -e "$list" ]; then
    if state=$("$program/tactotum" service status 2>/dev/null); then
        case "$state" in
            *"
Running: "*) stop "A task is running. Try again when it is done, or end it with \"tactotum stop\"." ;;
        esac
        was_running=yes
        "$program/tactotum" service stop >/dev/null || stop "The service that is running does not want to end."
    fi
fi

# Every file and every folder that is made here is written down, folders with a slash at the end.
made=$(mktemp)
trap 'rm -f "$made"' EXIT
folder() {
    [ ! -d "$1" ] || return 0
    folder "$(dirname -- "$1")"
    mkdir -- "$1"
    printf '%s/\n' "$1" >>"$made"
}
forget_old() {
    # What the older version has put there and this one does not. Its folders stay ours if they were.
    while IFS= read -r old; do
        case "$old" in
            */) [ ! -d "$old" ] || printf '%s\n' "$old" >>"$made" ;;
            *) rm -f -- "$old" ;;
        esac
    done <"$list"
}
[ ! -e "$list" ] || forget_old

copy() { # everything in the folder $1 goes to the folder $2
    (cd "$1" && find . -type f -o -type l) | sort | while IFS= read -r file; do
        file=${file#./}
        folder "$(dirname -- "$2/$file")"
        # Never into a file that a program has open.
        rm -f -- "$2/$file"
        cp -P -- "$1/$file" "$2/$file"
        printf '%s\n' "$2/$file" >>"$made"
    done
}
copy "$here/lib/tactotum" "$program"
copy "$here/bin" "$bin"
copy "$here/share" "$share"
# Not every desktop looks for programs in ~/.local/bin.
sed "s|^Exec=.*|Exec=\"$program/tactotum-window\"|" "$here/share/applications/tactotum.desktop" \
    >"$share/applications/tactotum.desktop"
printf '%s\n' "$list" >>"$made"
sort -u "$made" >"$list"
# Desktops look again when the folder has changed.
touch -c "$share/icons/hicolor"

printf '%s is in %s.\n' "$new" "$program"
if ! command -v adb >/dev/null; then
    case "$(sed -n 's/^ID\(_LIKE\)\{0,1\}=/ /p' /etc/os-release 2>/dev/null | tr '"\n' '  ') " in
        *" debian "* | *" ubuntu "*) how="sudo apt install adb" ;;
        *" fedora "* | *" rhel "*) how="sudo dnf install android-tools" ;;
        *suse*) how="sudo zypper install android-tools" ;;
        *" arch "*) how="sudo pacman -S android-tools" ;;
        *) how="" ;;
    esac
    printf '\nIt still needs "adb", which speaks to the phone%s\n' "${how:+: $how}"
fi
case ":$PATH:" in
    *":$bin:"*) call=tactotum ;;
    *) call=$bin/tactotum
        printf '\nYour shell does not look into %s yet. Most do after you have logged in again.\n' "$bin" ;;
esac

unit=${XDG_CONFIG_HOME:-$home/.config}/systemd/user/tactotum.service
if [ "$was_running" = yes ] || [ -e "$unit" ]; then
    "$program/tactotum" service restart
elif [ "$service" = ask ] && [ -t 0 ]; then
    printf '\nShall its service start whenever you log in? Tasks are only done while it runs. [Y/n] '
    read -r answer || answer=n
    case "$answer" in [nN]*) service=no ;; *) service=yes ;; esac
fi
if [ "$service" = yes ]; then
    "$program/tactotum" service install || true
elif [ ! -e "$unit" ]; then
    printf '\n"%s service install" lets its service start whenever you log in.\n' "$call"
fi
printf '\nNow look whether everything is there:\n  %s doctor\n' "$call"
