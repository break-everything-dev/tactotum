# The phone

How Tactotum sees and moves a phone. The parts are [`helper/`](../helper), which runs on the phone,
[`crates/adb`](../crates/adb), which speaks with the ADB server, and [`crates/device`](../crates/device), which puts
everything about one phone together. What the helper and the laptop say to each other is in
[helper-protocol.md](helper-protocol.md).

## Looking

The helper keeps one `UiAutomation` open, which is how Android lets a test program see what assistive technology sees.
It needs no app on the phone and no permission from its owner beyond USB debugging. Screen readers go on working.

- **All windows, the front one first.** The keyboard is only mentioned, not described. The status bar, notices that
  slide in, the volume and small films are left out. The open shade is a window like any other.
- **Boxes that say nothing are left out**, and what lies in them moves up. Android is asked to leave out what is only
  layout, which halves the list.
- **It never waits for stillness.** Things that vanish while they are being read are skipped. If a window comes or goes
  meanwhile, everything is read again.
- **What is in a password field is never passed on**, not even after the app has been told to show it.
- Android 13 and newer send a node together with what lies in it if they are asked to, and are then about three times
  as quick.

### How long it takes

Measured by `cargo run -p tactotum-device --example measure`, on Androids that are emulated with KVM on GitHub's runners.
Half of all measurements were quicker than this. These are not real phones: those have other processors and a cable or
Wi-Fi in between, and we have not measured one yet. Every run of the workflow *Phone* writes new figures into its summary.

| | Android 10 | Android 14 | Android 16 |
|---|---|---|---|
| look at the list of settings, about 30 things | 13 ms | 5 ms | 11 ms |
| the same with `uiautomator dump` | 1,163 ms | 1,931 ms | 2,009 ms |
| a picture, 1024 pixels high | 91 ms | 36 ms | 52 ms |
| the same with `screencap`, full size | 164 ms | 168 ms | 254 ms |
| look, scroll, wait until nothing has moved for 0.1 s, look again | 671 ms | 577 ms | 535 ms |
| ask whether the phone is awake and in use | 15 ms | 5 ms | 12 ms |

A task looks after every gesture, so the first line is what makes the difference.

## Touching

A gesture carries the number of the look that it is meant for. Before anything is touched, the helper asks Android
again which windows there are, and refuses if

- somebody has touched the glass since the work began (`TakenOver`),
- an app that is out of bounds can be seen, unless the gesture leaves it (`OutOfBounds`),
- another window has come to the front, or the place belongs to another window now (`ScreenChanged`), or
- the thing is no longer there (`Gone`). If the list has changed since, it is read again and the thing is looked for
  by its texts, because lists use the same boxes for other rows when they move. Figures may differ: clocks go on.

The *generation* counts changes of the main windows and of the way the phone is held. The keyboard, notices and the
volume do not change it, so that they do not get in the way of every gesture. What lies under one of them is reached
through the app instead of through the glass.

While a page slides in, a finger lands where the page is at that moment, and so on something else than what we were told
lies there. So once for every page we wait until it has arrived, for a second at most: when settling, or else before the
first touch, and then the place is found anew. Android 10 and newer say when no window moves any more. A few never do;
the helper notices that and does not ask them again.

Sometimes Android lets no finger through all the same, and says so. Nobody has received it then, so it is tried
again for up to 1.5 seconds, as soon as something changes and at least every 40 milliseconds, each time after all these
questions and with the place found anew. Only then the app is asked directly.

The finger goes where the thing itself is touched, not something that lies on it: a box in the middle of a row is not
the row. If a phone does not let us touch the glass, the app is asked to do the same.

Text is put into the field directly. If the field refuses, it is pasted, and the clipboard gets back what was in it. If
that does not work either, it is typed.

## Settling

`settle` waits until Android has reported no change for a while. A gesture counts as a change. Something that changes
again and again in the same place for 0.8 seconds is taken for a clock and ignored. An app that has been put in front
but shows no window yet counts as movement, and `Screen::blank` says that the window in front does not hold anything yet.

## Opening apps

An app comes to the front as it was left, as its icon does it, or *afresh*: at its first page, and what was open in it is
closed. The page in front may belong to another app than the one that was opened: the list of default apps lies among the
settings but is a page of another package. `Screen::package` says whose page it is, and `Screen::task` which app was
opened to get there. While one app takes the place of another, `task` is the new one already and `package` still the old
one; then `Screen::activity` is empty. If the shade of notices is open, `package` is the system and `task` is the app beneath it.

## Fingers

What we do ourselves does not go through the glass, so whatever comes from `/dev/input` is a person. During work this
ends it. While somebody shows how something is done, it is how we know what they did: the screen is read while the
finger is still down, before the app can do anything.

## Waking and unlocking

See [decision 6](decisions/0006-unlocking.md). The helper wakes the phone and asks for the lock screen to go. If a code
is wanted, it looks for the place where it is entered, types it or draws the pattern, and waits for the verdict. A
code is tried once. It is not tried at all if it is of another kind, if the phone makes us wait, or if the place was
not found. Over Wi-Fi without encryption it is not sent.

We say that a code was wrong only if the phone has shown it: the field was emptied after the code was confirmed, or,
after a pattern, the lock screen says something else than before. If the phone stays locked without either, we say that we do not know why.
In both cases the code is not tried again.

If the laptop vanishes, there is nobody who could tell the phone to lock again. So the helper remembers that it has
opened the phone, and locks it when it has been alone for 20 seconds: a cable that wobbles is back by then. Over Wi-Fi it
takes up to 35 seconds more until it notices. It does not lock what a person has opened, or has touched since. It outlives
the shell that has started it, but not Android ending ADB itself with everything that belongs to it, for example when USB
debugging is turned off. Then the phone stays open until its own time is up.

How we tell encrypted Wi-Fi from the old kind: the name of the connection says so, or the port is the one that the
phone gives as its encrypted one. If in doubt, it counts as not encrypted.

## The moving image

[scrcpy's server](../crates/device/assets/scrcpy) encodes the screen, and on Android 13 and newer the sound. One stream
serves the film and everybody who watches; it begins with the first of them and ends with the last. Whoever joins gets
everything since the last frame that stands alone, because a still screen sends nothing new. A phone that cannot encode
video sends four pictures each second instead. A film ends with a picture that was asked for at the end, because a slow
encoder holds back the one that shows what came of it. While a code is entered, nobody sees anything, live or in the film.

A camera can be made ready while the phone is being unlocked. It keeps nothing until it is told to film, and then begins
with the first picture that the phone has made after that, by the phone's own clock: whatever the owner had left open
is not on the film.

How films are kept is described in [`crates/film`](../crates/film/src/lib.rs).

## Notices

A notice with buttons needs somebody who is told of the tap. Usually that is an app, and we are none. But the helper
hears of every click on the phone, as a screen reader does. Behind the word on each of our buttons there are letters
without width, others for each notice, so that our *Later* can be told from everybody else's. (An interface of our own
as the target of the button was tried first: Android 10 to 16 only pass taps on to what Android itself has made.)

## Who else can use the phone

Whoever can reach ADB's server on this computer (at `127.0.0.1:5037`, which means every user and most programs) can use a
phone that has allowed this computer. That is how ADB works and not our doing, but we start the server if there is none,
and leave it running. `adb kill-server` ends this until a program needs ADB again; turning off USB debugging on the phone
ends it for good.

## Known limits

- All of this was tried on Google's emulators, Android 9 to 16, and never on a real phone. Makers change their lock
  screens, and so unlocking is the likeliest thing to need work on a phone in the hand.
- On Android 15 a wrong pattern is reported as "does not say why" instead of "wrong", and so the test `a_pattern_is_drawn`
  fails there. A pattern leaves no field behind that is emptied, so there is only the message to go by.
- Pairing and connecting over Wi-Fi were only tried against a made-up ADB server.
- Android 9 and slow encoders: a film may lack its end, or a moment when the phone was turned, if the encoder is
  seconds behind. We wait up to three seconds for the last picture, and the log says so if it did not come.
- On a slow Android 9 the right PIN may be refused directly after a wrong one: its lock screen hears late what was typed.
- Android 13 keeps a notice whose button was tapped in the open shade until the shade is closed. The tap counts at once.
- The sound of a film needs Android 13, and a phone that can encode it. Without it the film is silent.
- The dark panel was only checked not to disturb anything, because an emulator has no panel to look at.

## Trying things out

```bash
scripts/emulator.sh 34                          # an Android in this computer; needs /dev/kvm to be of use
cargo run -p tactotum-device --example look     # what we see of the phone, and how long it takes
scripts/check-phone.sh                          # everything, with our own test app
scripts/check-phone.sh a_list                   # one test
gh workflow run phone.yml -f versions='[33]'    # everything, on another version of Android, on GitHub
helper/build.sh                                 # after a change to the helper; commit the file that it writes
```
