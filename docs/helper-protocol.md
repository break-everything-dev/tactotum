# What the laptop and the helper say to each other

The helper is the Java program in [`helper/`](../helper). Its other half is
[`crates/device/src/helper`](../crates/device/src/helper). Both are always changed together: the laptop brings the
helper along and only speaks with one that was built from the same file, so there are no versions to negotiate.

## Coming and going

1. The laptop looks in `/proc/net/unix` for a socket called `tactotum-VERSION-TOKEN`. `VERSION` is a number made from
   the helper's file, `TOKEN` is random. If there is one of the same version, it is used. One of another version is
   asked to `quit`, because Android has only one place for a program like this.
2. Otherwise the file is written to `/data/local/tmp/tactotum-VERSION-TOKEN.jar` and started with `app_process`. The
   helper deletes the file as soon as it runs, opens the abstract socket of the same name and prints `ready`.
3. The laptop connects through ADB (`localabstract:…`). The helper only lets in the users `shell` and `root`, which is
   what ADB is; apps on the phone are turned away.
4. When nobody has been connected for 20 seconds, the helper ends. What a connection has begun (work, a notice,
   watching) ends with that connection.
5. The laptop says `here` every ten seconds. The helper hangs up on one from which it has heard nothing for 30 seconds,
   because ADB does not notice for a long time that a laptop is out of reach of the Wi-Fi.
6. Who leaves on purpose says `bye`, and the phone stays as it is. If the last one has gone without it, the helper locks
   the phone before it ends, provided that it has opened it itself and nobody has touched the glass since.

## Messages

Every message, in both directions, is

```text
bytes 0-3   how long the words are, the highest byte first
bytes 4-7   how many other bytes follow the words
            the words: JSON in UTF-8
            the other bytes: a picture, or a code that must not become part of the words
```

The laptop asks `{"id": 7, "do": "look"}`. The answer has the same number, `{"id": 7, "ok": …}` or
`{"id": 7, "failed": KIND, "why": "…"}`. Several questions may be under way at once and are answered in any order. News
comes without being asked for: `{"news": …}`.

| `do` | with | answer |
|---|---|---|
| `hello` | | `{"version", "can_touch"}` |
| `feels_fingers` | | whether touches on the glass can be noticed |
| `look` | | a `core::screen::Screen` |
| `clock` | | the time by which the moving image is timed, in microseconds |
| `picture` | `longest`, `exact` | `{"generation", "micros", "width", "height", "screen_width", "screen_height"}`, and a JPEG, or a PNG if `exact` |
| `act` | `gesture`: a `core::gesture::Gesture`, `look`: the number of the look it is meant for | nothing |
| `settle` | `quiet`, `limit` in milliseconds | whether it became quiet |
| `apps` | | a list of `core::phone::App` |
| `presence` | | a `core::phone::Presence` |
| `begin` | `out_of_bounds`: packages, `despite_fingers` | nothing. The screen stays on until `end` |
| `end` | | nothing |
| `unlock` | `kind`: `pin`, `password`, `pattern` or null; the code as other bytes | `{"result", "wanted"}`, see `Lock.java` |
| `lock` | | whether the phone went to sleep |
| `notice` | `title`, `text`, `buttons`: a list of `{"answer", "name"}` | whether it is shown |
| `remove_notice` | | nothing |
| `watch` | | nothing. From now on, `moment` is news |
| `stop_watching` | | the last `Screen` |
| `quit` | | none; the helper ends |
| `here` | | none |
| `bye` | | none; the laptop hangs up |

Kinds of failure: `screen_changed`, `gone`, `out_of_bounds`, `taken_over` (in all four nothing was touched),
`no_such_app`, `other`.

News: `"finger"` (somebody touched the glass or pressed the power button), `"presence"` (the screen went on or off),
`{"answer": "skip"}` (a button of the notice), `{"log": "…"}` (what the helper says about itself; never a text from the
screen, and nothing about codes), `{"moment": …}` (a `core::demonstration::Moment`).
