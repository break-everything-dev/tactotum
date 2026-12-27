# Changelog

What users notice. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), the versions follow
[Semantic Versioning](https://semver.org/).

## Unreleased

## 0.1.0 - 2026-12-28

The first version. Tried on emulators with Android 9 to 16, and not yet on a phone in the hand:
[what is known not to work](https://github.com/break-everything-dev/tactotum/blob/main/docs/phone.md#known-limits).

### Added
- A window with the day on one line: what was done, what is running, what comes. Tasks can be started, put off and left
  out there, and questions answered. *Stop* is in the same place on every page. What went wrong stays on top until
  somebody has seen it, and the days before can be looked at.
- In the window: a time in the sentence, such as "turn off the lamps every weekday at 22:30", becomes the time of the task,
  and a task without a time says that it never starts by itself. A pause can have an end.
- Advice which model to take, from the memory of the computer and what came of trying them, and for every service on the
  internet who gets to see the phone's screen.
- In the window: a directory of tasks to search and sort; writing a task in one's own words, with the schedule read back
  at every letter; and every run step by step, with the picture, the reason and the time of each.
- In the window: the phone itself, to be touched and written on; connecting it step by step; showing how something is
  done, of which a task is made; the notebooks with their earlier versions and journals; all settings; and a short way
  from the first start to the first success.
- Schedules in plain English, from "weekdays at 7:30" to "the last Friday of the month at 5pm", understood without a model
  and read back in clear words, also in the middle of the sentence that says what to do. Notices five minutes before, with
  *Skip* and *Later*.
- A task can be left out the next few times, on a day or at one time, and everything can pause until a day. What went wrong
  is shown until you have seen it, also the next morning. A question to you waits for a quarter of an hour.
- A service that keeps the time, does one thing at a time on each phone, makes up for what a sleeping laptop has missed, and
  gives the phone back as it was. Films and pictures are thrown away after three days.
- A film of every run that is there even if the laptop loses its power in the middle, with the phone's sound from Android 13
  on. The phone can be turned meanwhile, and its own screen can stay dark.
- A sleeping phone is woken, unlocked with PIN, password or pattern, and locked again, even if the laptop vanishes in
  the middle. A code is tried once, and never sent over Wi-Fi without encryption.
- A finger on the phone ends a run at once. The notice before a task also comes on the phone, with *Skip*, *Later* and
  *Start now*.
- Android 9 and newer, by cable or Wi-Fi. Nothing is installed on the phone, and nothing is left behind.
- Notebooks and journals for tasks that go on from where they stopped.
- Tasks are worked out by a model once and then done from memory, without asking it again. If an app has changed, only the
  part that does not fit any more is worked out anew. Apps are opened reliably, whatever page they were left on.
- Showing a task on the phone instead of describing it: it becomes plain English with the doubtful places marked.
- Models of your choice, on your own computer with Ollama or from Anthropic, OpenAI, Google and others that speak like them.
- Money is out of bounds: banks, tills and buttons that pay are refused by the program itself, whatever a model wants. Where
  money could be spent, such as in shops and rides, only what is known to be harmless is touched. This is a filter and no
  guarantee; `docs/guard.md` says how good it is.
  Messages are only sent and things only deleted if the task may, or if you say yes to that one message. Only what
  Tactotum has written itself in the same run is ever sent; a draft of yours is neither sent nor touched, and what was not
  sent is taken out of the field again. The same goes for an assistant that uses your phone through Tactotum.
  A task that wants something sent is never reported as done if nothing has gone out.
- The command `tactotum` for everything that the window can do, with JSON for scripts.
- A package for Linux that brings everything except `adb` and installs for one user, without a password.
  `tactotum uninstall` removes the program as well.
- `tactotum mcp`, with which Claude and other assistants can use the phone and the schedule, without ever touching money.
