# Tasks

A task is a text file. The window and `tactotum add` write it for you, and you may write it yourself:

```markdown
---
when: every day at 19:30
memory: own
---
Open Lumen and switch on the ceiling lamp in the living room.
```

It lies in `~/.config/tactotum/tasks/`, and the name of the file is the name of the task: `evening-lights.md`. The service
notices at once when a file is new, changed or gone. Comments, empty lines and lines that it does not know stay as they
are when Tactotum changes something else in the file.

## What to write

Write it as you would tell a friend who holds your phone. Name the app, and say how to recognise that it is done:

> Open Lumen and switch on the ceiling lamp in the living room. If it is on already, leave it on.

> Open the weather app. If it says rain for today, open Chatter and write “Take an umbrella” to Robin.

You need not say where things are on the screen. The first time a model works out the way; after that Tactotum knows it
and walks it without asking anybody, until an update of the app moves something. `tactotum show` lists the steps that it
knows, and `tactotum forget` has them worked out again.

## The lines above it

All of them may be missing.

| Line | What it means | Without it |
|---|---|---|
| `title: Evening lights` | what people call it | the name of the file |
| `when: weekdays at 7:30` | see [schedules](schedules.md) | only when you start it |
| `enabled: no` | the schedule rests | `yes` |
| `phone: …` | which phone, by its name in `tactotum phones --json` | the only one that is there |
| `memory: own` | what it remembers: `off`, `own` or a name, see [memory](memory.md) | `off` |
| `may: send, delete` | what it may do without asking you | it asks |
| `apps: com.example.lumen` | it may use only these apps | all that are not out of bounds |
| `in use: skip` | if somebody is using the phone: `wait`, `skip` or `run` | `wait` |
| `minutes: 5` | it gives up after this time, 1 to 600 | `10` |
| `film: no` | neither a film nor pictures of the steps are kept | `yes` |
| `models: careful` | another set of models from the settings | the usual set |

If a line makes no sense, the task does not run, and `tactotum list` says which line it is.

## What it may do

- **Money is out of bounds**, always. Banks, wallets, tills and buttons that pay are refused, and no line changes that. In
  shops, rides and wherever else money could be spent, only what is known to be harmless is touched. This is a filter and
  no guarantee; [the guard](guard.md) says how good it is and what a careful owner does besides.
- **Sending and deleting** needs you. The run asks on the desktop and in the window, and waits for a quarter of an hour,
  no longer, since the phone lies there unlocked meanwhile. No answer is a no. `may: send` allows it for this task once and for all.
- **Passwords, codes and captchas** are yours. The run ends and says that it needs you.
- **Your finger comes first.** Whoever touches the phone stops the run, and the phone stays as it is.

## Saying when in the same sentence

```console
$ tactotum add "Open Lumen and turn off all lights every day at 23:00"
I read a time in it: Every day at 23:00.
Take it as the schedule? [Y/n]
```

A time that belongs to the task itself stays in it: *Set the alarm to 7:00*, *Write to Robin that I come at 8*. If it is not
clear, Tactotum finds none, and `--when` says it. `--when ""` means that there is no schedule, whatever the sentence says.

## Just once

```console
$ tactotum do "Open Lumen and turn off all lights"
```

This does it now. If there is a time in the sentence, it asks whether to do it then; `--now` does without the question.

## By showing it

`tactotum learn` watches what you do on the phone and makes a task of it, which you can look over and change.
