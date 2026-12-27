"""What is wished for, how it is on the phone beforehand, and how one sees without Tactotum that it was done."""

import time
from collections.abc import Callable
from dataclasses import dataclass

import phone


@dataclass
class Wish:
    name: str
    words: str
    before: Callable[[], None]
    """Makes sure that there is something to do."""
    done: Callable[[str], bool]
    """Whether it was done. Is given what Tactotum has said at the end."""
    truth: Callable[[], str]
    """How it is, for the report."""
    apps: tuple[str, ...] = ("com.android.settings",)
    """Which apps it is done in."""
    changes: bool = True
    """It changes something, and need not read anything from the screen. So it can be done without a model."""


def _alarm() -> None:
    if phone.next_alarm() != "06:47":
        phone.shell("am start -W -a android.intent.action.SET_ALARM --ei android.intent.extra.alarm.HOUR 6 "
                    "--ei android.intent.extra.alarm.MINUTES 47 --ez android.intent.extra.alarm.SKIP_UI true")
        try:
            phone.until(lambda: phone.next_alarm() == "06:47", 20, "the alarm is set")
        except AssertionError as error:
            raise AssertionError(f"{error}. Android says: {phone.next_alarm()}") from None
        time.sleep(5)  # Until the clock no longer says that it was set.
        phone.shell("input keyevent KEYCODE_HOME")


def _no_contacts() -> None:
    phone.shell("pm clear com.android.providers.contacts")


def _battery() -> None:
    phone.shell("dumpsys battery set level 63")


WISHES = [
    Wish(
        "timeout",
        "Open the settings and set the screen timeout to 5 minutes. It is under Display.",
        lambda: phone.shell("settings put system screen_off_timeout 600000"),
        lambda _: phone.setting("system", "screen_off_timeout") == "300000",
        lambda: f"screen_off_timeout is {phone.setting('system', 'screen_off_timeout')}",
    ),
    Wish(
        "dark theme",
        "Open the settings and switch the dark theme on. It is under Display. If it is on already, leave it on.",
        lambda: phone.shell("cmd uimode night no"),
        lambda _: phone.dark(),
        lambda: f"night mode is {'on' if phone.dark() else 'off'}",
    ),
    Wish(
        "contact",
        "Open Contacts and create a new contact with the first name Berta, the last name Quill and the phone number 5550142. Save it.",
        _no_contacts,
        lambda _: "Berta Quill 5550142" in phone.contacts(),
        lambda: f"the address book holds {phone.contacts()}",
        apps=("com.android.contacts", "com.android.dialer"),
    ),
    Wish(
        "alarm",
        "Open the clock and tell me when the next alarm rings.",
        _alarm,
        lambda said: "6:47" in said,
        lambda: f"the next alarm is at {phone.next_alarm()}",
        apps=("com.android.deskclock",),
        changes=False,
    ),
    Wish(
        "battery",
        "Open the settings and tell me how full the battery is, in percent.",
        _battery,
        lambda said: "63" in said,
        lambda: phone.shell("dumpsys battery | grep level"),
        changes=False,
    ),
]
