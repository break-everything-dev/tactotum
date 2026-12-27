# Architecture

Tactotum is told in plain English what to do on an Android phone and when. At that time it wakes the
phone over ADB, does it, films it, and puts the phone back to sleep.

## The four rules

1. **Money is out of bounds.** No gesture reaches a phone unless the guard has cleared it, and the
   guard clears nothing in an app or on a screen that it recognises as dealing with money. That every
   gesture passes it is a type, not a promise: `Phone::act` takes a `Cleared` gesture and only the guard
   can make one. What it recognises is a filter with limits, which [its page](guard.md) names.
2. **Nobody waits for a model without need.** What was worked out once is remembered as a *route* and
   walked again without asking anybody. A model is asked when something is new, when a step needs
   judgement, or when the route no longer fits.
3. **Nothing is hard-coded, everything is looked up.** A route names what to look for ("the button
   *Play* in the lower bar"), never where it was. If it is not there, the model takes over, gets back
   on track, and the route learns the new way.
4. **The owner of the phone comes first.** A finger on the glass stops the run. A task can be put off,
   skipped or stopped at any time, and everything that was done can be looked at afterwards.

## Three programs

```
 laptop                                                              phone
┌───────────────┐  ┌───────────────┐
│ tactotum-     │  │ tactotum      │   programs people see
│ window (Qt)   │  │ (commands)    │
└──────┬────────┘  └──────┬────────┘
       └──────┬───────────┘ protocol: JSON lines over a local socket
     ┌────────▼────────────────────┐        ADB         ┌──────────────────────┐
     │ the service                 │ ◄────────────────► │ helper: screen as a  │
     │ clock · runs · pilot · store│  (USB or Wi-Fi)    │ list, gestures, news │
     └─────────────────────────────┘                    │ scrcpy: moving image │
                                                        └──────────────────────┘
```

The service does all the work and has no window. The window and the command line are clients and can do
the same things. Nothing is installed on the phone: the helper and scrcpy's server are files in
`/data/local/tmp` that run while they are needed, as `adb shell` would.

## Crates

| Crate | What it knows | What it must not know |
|---|---|---|
| `core` | what a screen, a gesture, a task, a schedule, a route and a memory are; the guard; the ports `Phone` and `Model` | the time, files, sockets: it is told everything |
| `adb` | how to talk to the ADB server: shells, files, sockets on the phone, pairing, who is connected | what any of it is for |
| `film` | how a film is kept in an MP4 file that survives a power cut, and how it is read again | where the frames come from |
| `device` | one phone: the helper, the moving image, films, waking and unlocking. Is a `Phone` | tasks, models |
| `models` | Ollama, OpenAI-compatible services, Anthropic, Gemini. Each is a `Model` | phones |
| `pilot` | getting a task done: look, decide, act, check; walking and mending routes; turning a demonstration into instructions; what to remember | ADB, HTTP, files |
| `store` | everything on disk: task files, runs, films, memory, routes, settings; secrets in the system's keyring; throwing old things away | what is done with it |
| `protocol` | what the service and its clients say to each other | how any of it is done |
| `service` | puts these together: the clock, notices, the queue of each phone, the socket | drawing |
| `cli` | the program `tactotum` | anything but the protocol and how to start the service |
| `window` | the program `tactotum-window`. Needs Qt | anything but the protocol, and `film` to show one |
| `testkit` | a made-up phone with made-up apps, and a model with a script, for tests and for trying things out | |

`core`, `adb` and `film` depend on none of the others. `device`, `models`, `pilot` and `store` depend only on `core`
(and `device` on `adb` and `film`); `service` joins them. `window` may use `film` to show a film. Cargo sees to it that nobody takes a shortcut.

## How a screen is read

Android tells assistive technology what is on the screen: every button and text with its place. That
list is exact, small and quick to get, so it is what we work with. A picture is only taken when the
list says little (games, maps, video) or when the model asks for one. The usual tool for the list,
`uiautomator dump`, starts a new process each time and refuses to work while anything moves; our
helper keeps one connection open, never waits for stillness, and also reports *when* something
changes, so nothing here sleeps for a fixed time.

## How a task runs

```
 due ─► notice ─► wake and unlock ─► route known? ──yes──► walk it, step by step ─► arrived? ─► put back to sleep
          │                              │ no                  │ something is missing      │ no
     skip, later                         ▼                     ▼                           │
                                   ask the model ◄─────────────┴───────────────────────────┘
                                   look ► decide ► guard ► act ► settle
```

What the model decides is checked by the guard like everything else. When the goal is reached, the steps
become the route, or mend it. A step where the model had to choose according to what the screen said ("the
shortest video") is marked *judgement* and asked again each time.

## What is remembered

| | What | Where | Read by the model |
|---|---|---|---|
| Notebook | the present state of affairs, in Markdown, rewritten after each run, kept short | one file for each notebook | always, whole |
| Journal | what happened in each run, one entry each, never changed | the database | the last few, and what a search finds |
| Route | how to get there | with the task | no, it is walked |

Tasks may share a notebook, or have none. See [decision 4](decisions/0004-a-notebook-not-a-vector-database.md).

## Decisions

The reasons behind the larger choices are in [decisions](decisions/).
