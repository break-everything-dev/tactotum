# The service

One small program keeps the time and does the work. The window and the commands only talk to it. It starts by itself when
one of them needs it, and it should be there when a task is due:

```console
$ tactotum service install      # systemd starts it whenever you log in
$ tactotum service status
$ tactotum service uninstall    # your tasks stay
```

`tactotum service` without a word runs it in the terminal. A second one is refused. `tactotum doctor` looks whether
everything is there that it needs, and says what to do.

At rest it does nothing at all: it sleeps until the next time that something is due.

## The laptop has to be awake

A laptop that sleeps does nothing, and neither does its Wi-Fi. There are three ways:

1. Leave it on. While a task runs, Tactotum keeps it from falling asleep by itself, but it does not keep it awake for
   hours before that.
2. Let Tactotum wake it, shortly before a task is due:

   ```console
   $ tactotum settings wake_computer true
   ```

   This is off at first, because a laptop in a bag should not wake up. It needs systemd 254 or newer and the unit from
   `tactotum service install`; without them the task is made up for when you open the lid. Many laptops go back to sleep at
   once, or do not wake at all, while their lid is closed and no screen is connected: that is decided by `HandleLidSwitch`
   in `/etc/systemd/logind.conf` and by the firmware. Try it once before you rely on it.
3. Do nothing. What could not start on time is made up for within two hours (`late_minutes`).

If you are logged out, nobody keeps the time. `loginctl enable-linger` lets your services run all the same, but the keyring
stays closed until you log in, so a phone with a code cannot be unlocked then.

## Where things are

| | |
|---|---|
| Settings and [tasks](tasks.md) | `~/.config/tactotum/` |
| [Notebooks](memory.md), journals, known ways, the list of runs | `~/.local/share/tactotum/` |
| Films, pictures and the log | `~/.local/state/tactotum/` |
| Codes of phones and keys of model services | the keyring of your desktop, never a file |

Only you can read any of it. `TACTOTUM_HOME` puts everything into one folder, for trying things out. A folder that is there
already keeps its rights, and one in which everybody may write is refused.

Films and pictures are thrown away after three days (`tactotum settings keep_days 7` for a week), unless you
`tactotum keep` a run. If the disk is nearly full, the oldest films go first.

`tactotum uninstall` lists all of this and deletes it if you say so, with the program if it was
[installed](install.md) by `install.sh`. If it came in another way, it says which files you have to delete yourself.

## If something goes wrong

**The phone stays locked after you have changed its PIN.** Tactotum sends a code that was refused no more, so that the phone
does not lock you out or erase itself. `tactotum doctor` and `tactotum phones` say so. Tell it the new one:
`tactotum unlock-code set`. Until then, tasks wait for you to unlock the phone.

The log is `~/.local/state/tactotum/tactotum.log`. It never grows beyond a megabyte and never holds codes or keys. For more
of it:

```console
$ TACTOTUM_LOG=debug tactotum service
```

## For developers

A made-up phone and a made-up model, with everything between them as it is in earnest:

```console
$ export TACTOTUM_HOME=$(mktemp -d)
$ cargo run -p tactotum --features pretend -- service --pretend
```

One test needs a keyring and is left out otherwise. In a session where GNOME Keyring or KWallet is open:

```console
$ cargo test -p tactotum-service --lib -- --ignored keyring
```

What clients and the service say to each other is described in `crates/protocol/src/`. An example of every line stands
in `crates/protocol/tests/version_1/`, and a test sees to it that they stay understood.
