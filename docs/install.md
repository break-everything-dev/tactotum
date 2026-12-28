# Installing

## What you need

- **Linux** on x86-64 with systemd, a desktop, and the GNU C library 2.35 or newer. The package is tried in
  containers with the current Fedora, Ubuntu, Debian, openSUSE and Arch, and with Ubuntu 22.04.
- **adb**, which speaks to the phone: `sudo dnf install android-tools` on Fedora, `sudo apt install adb` on Debian and
  Ubuntu, `sudo pacman -S android-tools` on Arch, `sudo zypper install android-tools` on openSUSE.
- **A phone or tablet** with Android 9 or newer and USB debugging. The window says how to switch that on.
- **A model** that decides about new steps: one in [Ollama](https://ollama.com) on your computer, or the key of a service.
  See [models](models.md).
- **A keyring** (KWallet or GNOME Keyring) if Tactotum is to unlock the phone or to keep the key of a service.

## Installing it

Download `tactotum-…-linux-x86_64.tar.gz` and the file with its checksum from the
[releases](https://github.com/break-everything-dev/tactotum/releases), and in the folder where they are:

```bash
sha256sum --check tactotum-*.sha256
tar xzf tactotum-*.tar.gz
cd tactotum-*/
./install.sh
```

It is put into `~/.local` for you alone; no password is needed. `install.sh` says what is missing, and asks whether the
service may start whenever you log in: tasks are only done while it runs.

If your shell does not find `tactotum` afterwards, log out and in again, or add `~/.local/bin` to your `PATH`.

## The first run

Open *Tactotum* from the menu, which leads you through connecting the phone and choosing a model. Or in a terminal:

```console
$ tactotum doctor                                   # what is missing, and what to do about it
$ tactotum phones                                   # is the phone there?
$ ollama pull gemma4:e4b                            # 6.6 GB; smaller ones are in the README
$ tactotum models choose ollama gemma4:e4b
$ tactotum unlock-code set                          # if the phone is locked
$ tactotum do "Open the settings and tell me how full the battery is"
```

The [command line](cli.md) and [tasks](tasks.md) have pages of their own. The window shows the moving picture of the phone
if your system has OpenH264, and single pictures otherwise.

## A newer version

Unpack it and run its `install.sh`. Tasks, notebooks and settings stay, and the service is started again. While a task is
running, `install.sh` refuses.

## Removing it

```console
$ tactotum uninstall
```

It lists what it will delete and asks first: the program, your tasks and notebooks, films, settings, and the codes and keys
in the keyring. It also says what stays: `adb`, your models, and debugging on the phone, which you can switch off there.
To keep your tasks, copy `~/.config/tactotum/tasks` first.

## From source

The command and the service need Rust 1.92 or newer. The window also needs Qt 6.8 or newer, with `qmake` in the `PATH`:

```bash
cargo build --release -p tactotum
cargo build --release -p tactotum-window
```

The programs are in `target/release`. Keep them in one folder: the window looks for `tactotum` beside itself.
`scripts/package.sh` makes the package. It is built on Ubuntu 22.04, so that it runs on older systems too.
