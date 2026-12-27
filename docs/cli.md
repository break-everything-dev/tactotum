# The command line

Everything that the window can do, `tactotum` can do as well. `tactotum --help` lists the commands, and
`tactotum COMMAND --help` says what each of them takes. This page shows how they belong together.

## The first day

```console
$ tactotum doctor                                        # what is missing, and what to do about it
$ tactotum models choose ollama qwen3-vl:8b              # who decides about the steps
$ tactotum do "Open Lumen and turn off all lights"       # try something, and watch it
$ tactotum add "Open Lumen and turn off all lights every day at 23:00" --title "Good night"
$ tactotum service install                               # be there tomorrow as well
```

## A phone

With a cable, the phone asks whether this computer may debug it, and that is all. By Wi-Fi, choose *Pair device with pairing
code* in the developer options of the phone:

```console
$ tactotum nearby                      # phones that offer to be paired or connected
$ tactotum pair 192.0.2.7:37099        # asks for the six digits that the phone shows
$ tactotum phones
$ tactotum unlock-code set             # if it is locked with a PIN, a pattern or a password. Asks for it
$ tactotum unlock-code try
```

Codes and keys are always asked for, or read from standard input. They are never part of a command, since those can be read
by other programs and stay in the history of the shell.

## Tasks

A task is named by the beginning of its name in `tactotum list`, or of its title, as long as that fits only one.

```console
$ tactotum list
$ tactotum show evening                # everything about it, with the way that is known
$ tactotum change evening --when "weekdays at 20:00" --may send
$ tactotum edit evening                # its file, in your editor
$ tactotum run evening                 # now, and watch it
$ tactotum next --days 3
$ tactotum skip evening tomorrow       # not tomorrow; “unskip” takes it back
```

[Tasks](tasks.md) and [schedules](schedules.md) have pages of their own, and so has [memory](memory.md).

## What was done

`tactotum next` and `tactotum list` begin with what went wrong or needs you, until you have seen it: in the terminal while it
ran, with `tactotum log`, in the window, or because you say so with `tactotum seen`. In JSON it stands in
`tactotum service status --json`, as `attention`.

```console
$ tactotum log                         # the latest runs
$ tactotum log last                    # the last one, step by step
$ tactotum film last                   # watch it
$ tactotum keep last                   # do not throw it away after a few days
$ tactotum seen                        # what went wrong need not be shown again
```

## In scripts

`--json` prints answers for other programs. `-` reads the instructions from standard input.

| Exit code | What it means |
|---|---|
| 0 | it worked, and what was to be done has been done |
| 1 | it did not work: there is no such task, say |
| 2 | the command was not understood |
| 3 | the service is not running |
| 4 | the run ended without having done the task, or the schedule was not understood |

```console
$ tactotum run evening && echo "The lights are out."
```

Completions for the shell: `tactotum completions bash > ~/.local/share/bash-completion/completions/tactotum`, and likewise
for `zsh` and `fish`.
