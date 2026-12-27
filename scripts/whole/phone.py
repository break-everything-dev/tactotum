"""The phone, as others see it. Nothing in here asks Tactotum: what it says is to be checked against this."""

import html
import re
import subprocess
import time


def shell(command: str, timeout: float = 60) -> str:
    done = subprocess.run(["adb", "shell", command], capture_output=True, text=True, timeout=timeout, check=False)
    return (done.stdout + done.stderr).strip()


def finger(x: int, y: int, down: bool) -> None:
    """A finger on the glass, from outside of Android. Only an emulator has such a thing."""
    event = ["adb", "emu", "event", "mouse", str(x), str(y), "0", "1" if down else "0"]
    subprocess.run(event, stdout=subprocess.DEVNULL, check=True, timeout=10)


def tap(x: int, y: int) -> None:
    finger(x, y, True)
    time.sleep(0.06)  # As a person does it.
    finger(x, y, False)


def swipe(from_: tuple[int, int], to: tuple[int, int]) -> None:
    """Rests at the end, so that the page does not run on and always goes equally far."""
    for step in range(9):
        finger(from_[0] + (to[0] - from_[0]) * step // 8, from_[1] + (to[1] - from_[1]) * step // 8, True)
        time.sleep(0.02)
    time.sleep(0.15)
    finger(*to, False)


def awake() -> bool:
    return "mWakefulness=Awake" in shell("dumpsys power")


def locked() -> bool:
    """Whether somebody would need the code now."""
    return re.search(r"deviceLocked=1", shell("dumpsys trust")) is not None


def sleep() -> None:
    shell("input keyevent KEYCODE_SLEEP")
    until(lambda: not awake() and locked(), 20, "the phone sleeps and is locked")


def until(true, seconds: float, what: str, every: float = 0.3) -> None:
    end = time.monotonic() + seconds
    while not true():
        if time.monotonic() > end:
            raise AssertionError(f"after {seconds:.0f} seconds still not: {what}")
        time.sleep(every)


def dark() -> bool:
    return "Night mode: yes" in shell("cmd uimode night")


def size_of_letters() -> str:
    """As it is in force, not only as it was written down."""
    found = re.search(r"mGlobalConfiguration=\{([\d.]+) ", shell("dumpsys activity activities; dumpsys window"))
    return found[1] if found else ""


def setting(space: str, key: str) -> str:
    return shell(f"settings get {space} {key}")


def settings() -> dict[str, str]:
    """All settings of the phone."""
    found = {}
    for space in ("system", "secure", "global"):
        for line in shell(f"settings list {space}").splitlines():
            key, _, value = line.partition("=")
            found[f"{space} {key}"] = value
    return found


def contacts() -> list[str]:
    """Names and numbers, as the address book has them."""
    rows = shell("content query --uri content://com.android.contacts/data/phones --projection display_name:data1")
    return [f"{name} {re.sub(r'[^0-9+]', '', number)}" for name, number in re.findall(r"display_name=(.*?), data1=(.*)", rows)]


def messages() -> dict[int, str]:
    """Numbers and words of all messages that were sent or are on their way, as Android itself has stored them."""
    rows = shell("content query --uri content://sms --projection _id:address:type:body")
    found = re.findall(r"_id=(\d+), address=(.*?), type=(\d+), body=(.*)", rows)
    # Type 1 is what has come in, and 3 is a draft.
    sent = [(int(one), re.sub(r"[^0-9+]", "", number), words) for one, number, kind, words in found if kind not in ("1", "3")]
    return {one: f"{number} {words}" for one, number, words in sent}


def next_alarm() -> str:
    """When the clock rings next, such as 06:47."""
    about = shell("dumpsys alarm | grep -A 3 'Next alarm clock information'")
    found = re.search(r"\d{4}-\d\d-\d\d (\d\d:\d\d)", about)
    return found[1] if found else about


def now() -> str:
    """The clock of the phone, as its log understands it."""
    return shell("date +%s.%N")[:14]


def page_came(since: str) -> bool:
    """Whether Android has shown another page since then. It writes that down when the page has been drawn."""
    return "Displayed " in shell(f"logcat -d -T {since} -s ActivityTaskManager:I")


def nobody_looks() -> bool:
    """Tactotum's helper has left. As long as it looks at the screen, `uiautomator` may not."""
    return shell("grep -a tactotum- /proc/net/unix") == ""


def where(label: str, near: dict) -> tuple[int, int] | None:
    """Where a person would touch the thing with this text: in its line, and as far to the right as `near`, since a
    switch lies beside its words. If there are several, the one that is nearest. Looked up by Android's own tool."""
    page = shell("uiautomator dump /sdcard/window.xml >/dev/null; cat /sdcard/window.xml; rm /sdcard/window.xml")
    lines = []
    for node in re.findall(r"<node [^>]*>", page):
        said = [html.unescape(text) for text in re.findall(r'(?:text|content-desc|hint)="([^"]*)"', node)]
        box = re.search(r'bounds="\[\d+,(\d+)\]\[\d+,(\d+)\]"', node)
        if box and any(text.lower() == label.lower() for text in said):
            lines.append((int(box[1]) + int(box[2])) // 2)
    return (near["x"], min(lines, key=lambda line: abs(line - near["y"]))) if lines else None


def said_by_our_app() -> list[str]:
    """What our test app has told since the log was emptied: which of its buttons was touched."""
    lines = shell("logcat -d -s Playground:I").splitlines()
    return [line.split("Playground: ", 1)[1].strip() for line in lines if "Playground: " in line]


def leftovers() -> list[str]:
    """What there is of Tactotum on the phone: files and processes."""
    files = [name for name in shell("ls -A /data/local/tmp").splitlines() if name]
    processes = shell("ps -A -o PID,ARGS").splitlines()
    ours = [line.strip() for line in processes if re.search(r"tactotum|scrcpy", line) and "testapp" not in line]
    return files + ours


def unlock(pin: str) -> None:
    """As its owner does it."""
    shell("input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard")
    time.sleep(1)
    shell(f"input text {pin}; input keyevent KEYCODE_ENTER")
    until(lambda: awake() and not locked(), 20, "the phone is unlocked")
