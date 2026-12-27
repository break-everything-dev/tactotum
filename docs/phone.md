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

Our own software-emulated Android 14 is about twenty times slower than a phone. There, a look at the 56 things in the
list of settings took 90 ms and `uiautomator dump` 6,400 ms.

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

The finger goes where the thing itself is touched, not something that lies on it: a box in the middle of a row is not
the row. If a phone does not let us touch the glass, the app is asked to do the same.

Text is put into the field directly. If the field refuses, it is pasted, and the clipboard gets back what was in it. If
that does not work either, it is typed.

## Settling

`settle` waits until Android has reported no change for a while. A gesture counts as a change. Something that changes
again and again in the same place for 0.8 seconds is taken for a clock and ignored. An app that has been put in front
but shows no window yet counts as movement, and `Screen::blank` says that the window in front does not hold anything yet.

## Fingers

What we do ourselves does not go through the glass, so whatever comes from `/dev/input` is a person. During work this
ends it. While somebody shows how something is done, it is how we know what they did: the screen is read while the
finger is still down, before the app can do anything.

## Waking and unlocking

See [decision 6](decisions/0006-unlocking.md). The helper wakes the phone and asks for the lock screen to go. If a code
is wanted, it looks for the place where it is entered, types it or draws the pattern, and waits for the verdict. A
code is tried once. It is not tried at all if it is of another kind, if the phone makes us wait, or if the place was
not found. Over Wi-Fi without encryption it is not sent.

How we tell encrypted Wi-Fi from the old kind: the name of the connection says so, or the port is the one that the
phone gives as its encrypted one. If in doubt, it counts as not encrypted.

## The moving image

[scrcpy's server](../crates/device/assets/scrcpy) encodes the screen, and on Android 13 and newer the sound. One stream
serves the film and everybody who watches; it begins with the first of them and ends with the last. Whoever joins gets
everything since the last frame that stands alone, because a still screen sends nothing new. A phone that cannot encode
video sends four pictures each second instead. A film ends with a picture that was asked for at the end, because a slow
encoder holds back the one that shows what came of it. While a code is entered, nobody sees anything, live or in the film.

How films are kept is described in [`crates/film`](../crates/film/src/lib.rs).

## Notices

A notice with buttons needs somebody who is told of the tap. Usually that is an app, and we are none. But the helper
hears of every click on the phone, as a screen reader does. Behind the word on each of our buttons there are letters
without width, others for each notice, so that our *Later* can be told from everybody else's. (An interface of our own
as the target of the button was tried first: Android 10 to 16 only pass taps on to what Android itself has made.)

## Trying things out

```bash
scripts/emulator.sh 34                          # an Android in this computer; needs /dev/kvm to be of use
cargo run -p tactotum-device --example look     # what we see of the phone, and how long it takes
scripts/check-phone.sh                          # everything, with our own test app
scripts/check-phone.sh a_list                   # one test
helper/build.sh                                 # after a change to the helper; commit the file that it writes
```
