# Tactotum

**Does things on your Android phone while you are away.** You say what and when in plain English.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/today-dark.png">
  <img src="docs/pictures/today-light.png" alt="The page “Today”: a line with the tasks of the day, one of them running, with the picture of the phone beside it">
</picture>

A phone or tablet with Android 9 or newer is connected to your Linux computer, by cable or Wi-Fi. At the time that you
have named, Tactotum wakes it, does what you asked for, films it, and locks it again. Nothing is installed on the phone.

```console
$ tactotum do "Open the settings and tell me how full the battery is"
$ tactotum add "Open Gem Garden and collect the daily reward every day at 8" --title "Daily reward" --memory own
$ tactotum skip "daily reward" friday
```

Everything can be done in the window and on the command line.

## What it is good at

- **It learns the way.** The first time, a language model works out what to do. After that Tactotum knows the steps by
  heart and does them without asking anybody, in about the time that the app itself needs. It remembers *the button “Play”*
  and never a place on the screen, so it finds its way after an update; if something is really different, the model takes
  over there and the way is learnt anew.
  On an Android 14 in an emulator, once the way was known, a finger that never hesitates for more than half a second was
  hardly quicker: 6.1 seconds against 8.8 for setting the screen timeout, 4.6 against 6.3 for the dark theme, and 13.6 against 11.8
  for a new contact, connecting and unlocking included.
- **It reads the screen instead of looking at it.** Android can tell what is on the screen as a list. That takes about
  10 milliseconds, and a small model on your own computer is enough to understand it. Pictures are only used where the
  list says too little, such as in games and maps.
- **Schedules as you would say them**: *weekdays at half past 7*, *every other Tuesday at noon*, *the last Friday of the month
  at 5pm*. They are read back to you. Five minutes before, there is a notice with *Skip*, *Later* and *Start now*.
- **Show it instead of describing it.** Do it once yourself; Tactotum writes it down in plain English and asks where it is not sure.
- **It can remember.** A task may keep a notebook: one page on how things stand, which you can read and correct.
- **You can see what happened.** Every run is filmed, with its steps on the time line. Films are thrown away after three days.
- **It gets out of your way.** Touch the phone, and it stops at once.

## What it does not do

**It keeps away from money.** Banks, payment apps, checkouts and buttons that pay are refused by the program itself, whatever a
model wants, and there is no switch for that. It is a careful filter, not a guarantee: read
[how good it is](docs/guard.md#how-good-it-is) before you leave it alone with a phone on which your bank is signed in, and keep
the confirmation of purchases in the app store switched on.

It asks before it sends or deletes anything, unless you allow that for a task. It does not solve captchas, does not enter
passwords into apps, and does not get round a screen lock: it can type your code if you put it into your desktop's keyring.

## Models

You choose who decides. [Ollama](https://ollama.com) on your own computer keeps everything there; services that speak like
OpenAI, Anthropic and Google work as well, with a key of your own.

| Model for Ollama | Size | Small tasks done right | Tasks that it was not tuned for |
|---|---|---|---|
| `gemma4:e4b` | 6.6 GB | 33 of 33 | 23 of 24 |
| `qwen3-vl:8b-instruct` | 6.2 GB | 33 of 33 | 21 of 24 |
| `qwen3-vl:4b-instruct` | 3.3 GB | 33 of 33 | 20 of 24 |

On a made-up phone; [more figures](docs/pilot.md). Below 4 billion parameters they get lost.

Claude and other assistants can use the phone too, through the [Model Context Protocol](docs/mcp.md):
`claude mcp add tactotum -- tactotum mcp`.

## Getting it

Download the package from the [releases](https://github.com/break-everything-dev/tactotum/releases), unpack it and run
`./install.sh`. You need `adb`, and a model. [Installing](docs/install.md) has the details, and how to build it from source.

## Good to know

- **Your computer has to be awake** when a task is due. It can be told to wake up by itself (`tactotum settings wake_computer true`);
  a closed lid may prevent that. What was missed is made up for within two hours.
- **What leaves your computer:** nothing, as long as the model runs on it. A service on the internet gets to see your
  instructions and what is on the phone's screen, whenever it is asked. Tactotum itself reports to nobody.
- **USB debugging has to be on.** It lets the computers that you have allowed control the phone. While a phone is connected,
  other programs and users of the same computer can reach it through `adb` as well.
- **Removing it:** `tactotum uninstall` lists what it deletes and asks. What stays is said there: `adb` with its key, your
  models, and debugging on the phone, which you switch off there. Nothing of Tactotum stays on the phone.
- Some apps do not want to be used by programs. Whether you may is between you and their terms.

## Documentation

| For using it | For changing it |
|---|---|
| [Installing](docs/install.md), [the command line](docs/cli.md) | [Architecture](docs/architecture.md) and [decisions](docs/decisions/) |
| [Tasks](docs/tasks.md), [schedules](docs/schedules.md), [memory](docs/memory.md) | [The pilot](docs/pilot.md), [the guard](docs/guard.md), [the phone](docs/phone.md) |
| [Models](docs/models.md), [assistants](docs/mcp.md), [the service](docs/service.md) | [The window](docs/window.md), [contributing](CONTRIBUTING.md) |

## The name

From Latin *tactus*, touch, and *factotum*, the servant who does everything.

Tactotum is an independent project. It is not affiliated with or endorsed by Google, the makers of any phone or app, or the
providers of any model. Their names and trademarks belong to them. Android is a trademark of Google LLC.

## Licence

[MIT](LICENSE). The package brings other software along, under its own licences: see
[packaging/THIRD-PARTY.md](packaging/THIRD-PARTY.md).
