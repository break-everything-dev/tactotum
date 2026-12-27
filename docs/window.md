# The window

`tactotum-window` is a Qt Quick program in `crates/window`, bound to Rust with CXX-Qt. It does no work itself:
everything comes from the service over the socket that `crates/protocol` describes.

```bash
export TACTOTUM_HOME=/tmp/pretend                                 # a home of its own, to be thrown away
cargo run -p tactotum-window --example pretend_service &          # a made-up phone and invented tasks
cargo run -p tactotum-window                                      # … and the window on it
```

The scenes of the pretend service are `busy`, `quiet`, `question`, `many`, `fresh` and `trouble`. Building needs
Qt 6.8 or newer with `qmake` in the `PATH`.

## Look at it

```bash
export QT_QPA_PLATFORM=offscreen
cargo run -p tactotum-window --example photograph -- /tmp/pictures              # everything
cargo run -p tactotum-window --example photograph -- /tmp/pictures today-busy   # what has that in its name
```

A page that nobody has looked at is not done: 960×640 and 1440×900, light and dark, letters at 100 % and 150 %. CI
keeps the pictures of every run as an artefact.

## Where things are

| Place | Holds | May use |
|---|---|---|
| `src/model/` | the rules and the wording, as plain functions of what is known | `core`, `protocol` |
| `src/hub.rs` | what all pages share: what the service has told us, and asking it | `model`, `client` |
| `src/client.rs`, `src/start.rs` | the socket; starting the service | `protocol` |
| `src/moving/` | the phone's moving picture: receiving and decoding it, on threads of its own | `client` |
| `src/bridge/` | the objects that QML uses | `hub`, `model`, `moving` |
| `src/remembered.rs`, `src/single.rs` | `window.json`; one window for each home | |
| `src/testing/` | the pretend service. Only with the feature `testing` | everything |
| `qml/controls/` | buttons, fields, the phone's glass, the sign | `Theme` |
| `qml/day/`, `qml/pages/` | the pages and their parts | controls, one bridge each |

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
