# The window

`tactotum-window` is a Qt Quick program in `crates/window`, bound to Rust with CXX-Qt. It does no work itself:
everything comes from the service over the socket that `crates/protocol` describes.

```bash
export TACTOTUM_HOME=/tmp/pretend                                 # a home of its own, to be thrown away
cargo run -p tactotum-window --example pretend_service &          # a made-up phone and invented tasks
cargo run -p tactotum-window                                      # … and the window on it
```

The scenes of the pretend service are `busy`, `quiet`, `question`, `many`, `fresh`, `trouble`, `asleep` and `morning`; one of them
can be named after `--`. Building needs Qt 6.8 or newer with `qmake` in the `PATH`.

## Look at it

```bash
export QT_QPA_PLATFORM=offscreen
cargo run -p tactotum-window --example photograph -- /tmp/pictures              # everything
cargo run -p tactotum-window --example photograph -- /tmp/pictures today-busy   # what has that in its name
```

A page that nobody has looked at is not done: 960×640 and 1440×900, light and dark, letters at 100 % and 150 %. CI
keeps the pictures of every run as an artefact. The pictures of the README come from the same place:

```bash
cargo run -p tactotum-window --example photograph -- docs/pictures readme-
```

## Pages

| Page | For |
|---|---|
| Today | the day on one line: what was done, what is running, what comes; a question that waits; what went wrong and nobody has seen; something to do right now; the days before |
| Tasks | all of them, to search, sort, switch on and off |
| A task | in one's own words, with the times read back, what it may do, and what it remembers |
| Teach it | doing it once oneself; Tactotum writes down what it has seen, and asks where it is not sure |
| Phone | the phone, to be touched and written on; connecting it; its code |
| A run | what was done step by step and how it ended, with the film; its question, while it waits |
| Notebooks | what Tactotum remembers, to be read, corrected and taken back |
| Settings | models, what is out of bounds, films, letters, starting with the computer |

*Stop* stands at the foot of the rail on every page while something runs, and nowhere else.

At the first start a page helps with the phone, the model, starting with the desktop and a first task. With the window closed there is the icon
next to the clock. It speaks *StatusNotifierItem* over D-Bus; GNOME shows it with the extension AppIndicator, which
Ubuntu brings along. Without such a place, closing makes the window small instead.

Some things only the command line can do: `tactotum uninstall`, `tactotum mcp`, and everything with `--json`.

## Where things are

| Place | Holds | May use |
|---|---|---|
| `src/model/` | the rules and the wording, as plain functions of what is known | `core`, `protocol` |
| `src/hub.rs` | what all pages share: what the service has told us, and asking it | `model`, `client` |
| `src/client.rs`, `src/start.rs` | the socket; starting the service | `protocol` |
| `src/moving/` | the phone's moving picture and films: receiving, reading and decoding, on threads of their own | `client`, `film` |
| `src/bridge/` | the objects that QML uses | `hub`, `model`, `moving` |
| `src/remembered.rs`, `src/single.rs`, `src/autostart.rs` | `window.json`; one window for each home; starting with the desktop | |
| `src/testing/` | the pretend service, with a story and its pictures for each invented task. Only with the feature `testing` | everything |
| `qml/controls/` | buttons, fields, the phone's glass, the sign | `Theme` |
| `qml/pages/` | the pages and the window around them | everything below |
| `qml/day/`, `tasks/`, `run/`, `phone/`, `notes/`, `settings/` | the parts of a page | controls, one bridge each |

**QML decides nothing**: no rules, no sums, no sorting. If a sentence says something about a task, it is in `model/`;
only titles of buttons and headings are in QML.

### From the service to a page

```text
socket ─► client (a thread that sleeps) ─► hub ─► "something has changed" ─► bridge ─► view ─► QML
```

`model::known::Known` remembers what the service has said. Every page has a function `view(&Known, …)` that makes a
structure from it with exactly what the page shows, and a bridge that offers this structure as its property `view`.
When something changes, every bridge works out its view again, and leaves the page alone if the result is the same. A
bridge exists as long as its page does.

`Rows` keeps the objects of a list alive while it changes, by the field `key` of each row: focus and scrolling
survive. `tests/view_names.rs` finds names that QML asks for and no view has.

Nothing here polls, and nothing waits in the window's thread. Time passes only while the window can be seen: once a
minute, and once a second while something runs.

### Moving pictures

The service sends the phone's picture as H.264, or as single JPEG pictures if the window cannot decode that. The decoder
is OpenH264, loaded while the program runs, because H.264 is patented and Cisco pays only for its own library.

| | |
|---|---|
| Fedora | `sudo dnf install openh264` |
| Ubuntu 25.04 and newer, Debian 13 | `sudo apt install libopenh264-8` |
| Ubuntu 24.04, Debian 12 | `sudo apt install libopenh264-7` |
| openSUSE | `sudo zypper install libopenh264-8` |
| Arch | `sudo pacman -S openh264` |

`model/decoder.rs` says the right one in the settings. Without it everything works: the phone shows a few pictures each
second, and a run has the picture of every step instead of a film. `cargo test -p tactotum-window --all-features --lib --
--ignored` tests what needs the library.

### Drawing

Qt draws with the processor here, not with the graphics card (`QT_QUICK_BACKEND=software`, unless something else is
set). The pages are flat and seldom change, and a graphics driver would take more memory than all the rest. The figures
are below.

| The program as delivered, against the pretend service | Memory (PSS) | Of one processor core |
|---|---|---|
| Only the icon next to the clock | 40 MB | nothing measurable in 60 s |
| Today, nothing runs | 62 MB | nothing measurable in 60 s |
| Today, a task runs, with the phone beside it at 30 pictures a second | 80 MB | 7 to 9 % |
| Phone, 30 pictures a second in H.264 | 99 MB | 10 % |
| The window closed again after that | 75 MB | nothing measurable in 10 s |

From the start to the window it takes 0.1 to 0.13 s with warm caches. All of this was measured with two cores, X11
without a graphics card and a window of 1160×820.

## Design

Tactotum is a servant with good manners who keeps a daybook.

- **One line** is what everything hangs on: the trace that a finger draws. It runs through the day from the morning to
  tomorrow, dark as far as the day has come. Every run is a touch on it. The room between two touches grows with the
  time between them.
- **Paper, ink, blotter.** By day blue writing paper and brown ink, in the evening a brown room in which the paper's
  blue gives the light. Both sets were chosen; neither is worked out from the other. The pink of the blotter is that of
  a fingertip and means *here and now*: what is running, and what waits for the owner. Nothing else is pink. The colours
  are in `model/colours.rs`, with tests for their contrast.
- **What can be touched is round** like a fingertip; what is only to be read has the corners of a sheet of paper.
- **What Tactotum says itself is in italics**: how something went, why it did what it did, what it remembers.
- **The sign** is a finger that comes out of a cuff and touches something, which together is a T. It taps once for every
  step that is being done.
- **Letters**: Proza Libre. Symbols are Lucide's, as a font. `scripts/build-window-assets.py` makes all of these files.
- **Nothing opens beside the window**: what opens at a button is a `Slip`, which goes up where there is no room below. In a
  `Dialog`, Escape and a press beside it are the answer that nobody regrets, and a `grave` one has it as its main button.
- **Colour never says anything alone**: there is a sign and a word beside it.
- **Words**: short, warm, exact. *Task*, *notebook*, *the phone*; never "job", "context", "device". The button says what it
  does. Errors say what happened and what to do.

## Tests

`src/model` is tested as plain functions. `tests/qml` runs the whole window without a screen against the pretend
service, finds things by the names that a screen reader would say, and fails if Qt complains about anything.
`Stage.qml` has the words for it: `press("Stop")`, `see("Did not work")`, `lastAsked("stop")`.

```bash
cargo test -p tactotum-window --test window -- Today       # one group
```

`scripts/check.sh window` runs all of it, and `qmllint` and `qmlformat`; `scripts/check-qml.sh --fix` puts the QML in
order.
