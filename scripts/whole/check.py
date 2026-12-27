#!/usr/bin/env python3
"""Uses the package as its owner would, on a real Android with a real model, and looks for itself whether the phone did
what was wished. Called by scripts/check-whole.sh, which makes the place for it.

check.py PACKAGE MODEL [PARTS]     PARTS such as "bcg": only these. Installing (a), the films (e) and removing (i) are
                                   always there
"""

import json
import re
import subprocess
import sys
import time
import traceback
from datetime import datetime
from pathlib import Path

import film
import phone
from laptop import OUT, answer, files, last_run, model_seconds, notice, notices, press, secrets, systemd, tactotum
from wishes import WISHES, Wish

PIN = "2580"
PACKAGE, MODEL = Path(sys.argv[1]), sys.argv[2]
PARTS = sys.argv[3] if len(sys.argv) > 3 and sys.argv[3] else "bcdfghs"

results: list[tuple[str, str, bool, str]] = []
times: dict[str, dict[str, str]] = {}
films: list[tuple[str, dict]] = []


def note(part: str, what: str, good: bool, how: str = "") -> bool:
    how = " ".join(how.split())
    results.append((part, what, good, how))
    print(f"{'  ok ' if good else 'FAIL '} {part}. {what}: {how}\n", flush=True)
    return good


def moment(text: str) -> float:
    return datetime.fromisoformat(text.replace("Z", "+00:00")).timestamp()


def seconds(run: dict) -> float:
    return moment(run["ended"]) - moment(run["started"])


def effort(card: dict) -> str:
    did = card["run"]["effort"]
    steps = f"{did['steps_known']} known and {did['steps_decided']} decided steps"
    return f"{spent(card['run'])}, {did['questions']} questions, {steps}"


def spent(run: dict) -> str:
    """How long it took. On a computer of CI the model has no graphics card and takes most of it, so its part is told."""
    model = model_seconds(moment(run["started"]), moment(run["ended"]))
    return f"{seconds(run):.1f} s" + (f", {seconds(run) - model:.1f} s without the model" if model else "")


def outcome(card: dict) -> str:
    end = card["run"]["outcome"] or {}
    return f"{end.get('kind')}: {end.get('why')}"


def finished(name: str) -> dict:
    """The run that has just ended, with its steps for the log. Its film is looked at later."""
    card = last_run()
    for step in card["steps"]:
        at, decided = step["at_millis"] / 1000, step["decided_millis"] / 1000
        print(f"    {at:6.1f} s  {step['source']:5} {decided:5.1f} s  {step['what']}")
    films.append((name, card))
    return card


# a. Installing


def install() -> None:
    subprocess.run([PACKAGE / "install.sh", "--service"], check=True)
    state = systemd("is-active", "tactotum"), systemd("is-enabled", "tactotum")
    note("a", "install.sh starts the service through systemd", state == ("active", "enabled"), " ".join(state))
    first = systemd("show", "tactotum", "--property=MainPID", "--value")
    said = tactotum("service", "restart")
    second = systemd("show", "tactotum", "--property=MainPID", "--value")
    good = said.code == 0 and second not in ("0", first)
    note("a", "service restart", good, f"process {first}, then {second}")
    note("a", "service status", tactotum("service", "status").code == 0)
    said = tactotum("doctor")
    note("a", "doctor misses a model", said.code != 0 and "model" in said.text.lower(), said.text[-200:])
    tactotum("models", "choose", "ollama", MODEL)
    tactotum("models", "try", "ollama", MODEL)
    phone.shell(f"locksettings set-pin {PIN}")
    said = tactotum("unlock-code", "set", stdin=PIN + "\n")
    note("a", "the PIN goes into the keyring", said.code == 0 and secrets() != "", secrets())
    said = tactotum("unlock-code", "try")
    note("a", "the phone is locked and unlocked with it", said.code == 0, f"{said.text}, {said.seconds:.1f} s")
    said = tactotum("doctor")
    note("a", "doctor is content", said.code == 0, said.text[-200:])


# b. Wishes, c. the same as tasks


def prepare(wish: Wish, fresh: bool = False) -> None:
    """Undoes the wish. With `fresh`, the app begins with its first page, and otherwise where it was left."""
    if fresh:
        for app in wish.apps:
            phone.shell(f"am force-stop {app}")
    wish.before()
    phone.shell("input keyevent KEYCODE_HOME")
    time.sleep(3)
    # An app does not notice what was changed behind its back, and would show the old state as the present one. Without
    # its process it reads everything again, but still comes up with the page on which it was left. Android does the
    # same when memory is short.
    for app in wish.apps:
        phone.shell(f"am kill {app}")


def attempt(part: str, wish: Wish, name: str, *command: str, fresh: bool = False) -> dict:
    prepare(wish, fresh)
    said = tactotum(*command)
    card = finished(f"{wish.name}, {name}")
    good = said.code == 0 and wish.done(outcome(card))
    note(part, f"{wish.name}, {name}", good, f"{effort(card)}. {outcome(card)}. Really, {wish.truth()}")
    times.setdefault(wish.name, {})[name] = spent(card["run"]) + ("" if good else " ✗")
    return card


Move = tuple[str, tuple, bool]
"""What a finger does, where, and whether another page comes after it."""


def move(what: str, how: tuple) -> None:
    if what == "open":
        phone.shell(f"am start -W -n {how[0]}")
    elif what == "tap":
        phone.tap(*how)
    elif what == "scroll":
        phone.swipe(*how)
    elif what == "write":
        time.sleep(len(how[0]) * 0.15)  # Nobody types faster on glass.
        phone.shell(f"input text '{how[0]}'")
    elif what == "key":
        phone.shell(f"input keyevent {how[0]}")


def rehearse(steps: list[dict]) -> list[Move]:
    """Goes the way of a run with a finger, looks at each step where its thing is, and writes down what was done."""
    moves: list[Move] = []

    def do(what: str, *how) -> None:
        since = phone.now()
        move(what, how)
        time.sleep(2)
        moves.append((what, how, phone.page_came(since)))

    # A step says which app was in front of it, so the app that was opened is that of the next one.
    apps = [after["package"] for after in steps[1:]] + [steps[-1]["package"]]
    for step, app in zip(steps, apps):
        what, size = step["what"], step["screen"]
        name = re.findall("“(.*?)”", what)
        middle, low, high = size["width"] // 2, size["height"] * 7 // 10, size["height"] * 3 // 10
        if what.startswith("Opened"):
            do("open", phone.shell(f"cmd package resolve-activity --brief {app}").splitlines()[-1])
        elif what.startswith(("Tapped", "Wrote")) and name:
            label = name[-1]
            for _ in range(6):
                place = phone.where(label, step["place"])
                if place:
                    break
                do("scroll", (middle, low), (middle, high))
            else:
                raise AssertionError(f"{label} is nowhere")
            do("tap", *place)
            if what.startswith("Wrote"):
                do("write", name[0])
        elif what.startswith("Pressed back"):
            do("key", "KEYCODE_BACK")
        elif what.startswith("Pressed enter"):
            do("key", "KEYCODE_ENTER")
        # It scrolls by itself when something cannot be seen.
        elif not what.startswith("Scrolled"):
            raise AssertionError(f"nobody has said how a finger does this: {what}")
    return moves


def by_hand(wish: Wish, card: dict) -> None:
    """How long somebody needs who knows the way by heart, waits until a page is there, and then takes half a second for
    each movement."""
    try:
        # It goes when it has not been needed for a minute and a half.
        phone.until(phone.nobody_looks, 180, "Tactotum's helper has left")
        prepare(wish, fresh=True)
        moves = rehearse(card["steps"])
        print(f"by hand, {wish.name}: {moves}", flush=True)
        if not wish.done(""):
            raise AssertionError(f"the rehearsal did not get there: {wish.truth()}")
        for pause in (0.5, 1.0):
            prepare(wish, fresh=True)
            begun = time.monotonic()
            for what, how, page in moves:
                time.sleep(pause)
                since = phone.now()
                move(what, how)
                if page:
                    phone.until(lambda since=since: phone.page_came(since), 10, "the next page is there", every=0.05)
            took = time.monotonic() - begun
            time.sleep(1.5)
            if wish.done(""):
                slow = "" if pause == 0.5 else f" (pauses of {pause:.0f} s)"
                times[wish.name]["by hand"] = f"{took:.1f} s, {len(moves)} movements{slow}"
                return
        times[wish.name]["by hand"] = "did not get there"
    except AssertionError as error:
        times[wish.name]["by hand"] = f"not measured: {error}"
    finally:
        phone.shell("rm -rf /data/local/tmp/dalvik-cache")  # What `uiautomator` leaves behind.


def wishes() -> None:
    for wish in WISHES:
        try:
            attempt("b", wish, "do", "do", wish.words)
        except Exception as error:  # The others are to have their turn.
            note("b", wish.name, False, repr(error))


def tasks() -> None:
    for wish in WISHES:
        try:
            tactotum("add", wish.words, "--title", wish.name)
            attempt("c", wish, "first run", "run", wish.name)
            # As the first run has left the apps, and then as they are in the morning, when nobody has used them.
            for name, fresh in (("second run", False), ("third run, app closed before", True)):
                known = attempt("c", wish, name, "run", wish.name, fresh=fresh)
                if wish.changes:
                    asked = known["run"]["effort"]["questions"]
                    good = asked == 0 and outcome(known).startswith("done")
                    note("c", f"{wish.name}, {name}, without the model", good, effort(known))
            if wish.changes:
                by_hand(wish, known)
        except Exception as error:
            note("c", wish.name, False, repr(error))


# d. When it is time


def schedule() -> None:
    wish = WISHES[0]
    tactotum("settings", "notice_minutes", "2")
    tactotum("settings", "later_minutes", "1")
    for title in ("put off", "left out"):
        tactotum("add", wish.words, "--title", title)
    # Its owner tries it once, and then says when.
    attempt("d", wish, "tried first", "run", "put off")
    begun = time.time()
    for title in ("put off", "left out"):
        tactotum("change", title, "--when", "in 4 minutes")
    due = {one["title"]: one["at"] for one in answer("next")}
    prepare(wish)

    one = notice("left out", begun, 200)
    good = {"Skip", "Later", "Start now"} <= set(one["buttons"])
    note("d", "a notice with buttons comes", good, f"{one['title']} {one['buttons']}")
    press(one, "Skip")
    press(notice("put off", begun, 10), "Later")
    time.sleep(1)
    after = {one["title"]: one for one in answer("next")}
    gone, moved = after.get("left out"), after["put off"]
    note("d", "Skip leaves it out", gone is None or gone["skipped"], str(gone))
    good = moved["moved_from"] == due["put off"] and moved["at"] > due["put off"]
    note("d", "Later puts it off", good, str(moved))

    phone.sleep()
    at = moment(moved["at"])
    ended = lambda: [run for run in answer("log", "put off") if run["ended"] and moment(run["started"]) > begun]
    phone.until(ended, at - time.time() + 400, "it has run")
    card = finished("on time")
    late = moment(card["run"]["started"]) - at
    good = card["run"]["title"] == "put off" and wish.done("")
    said = f"{effort(card)}. {outcome(card)}. Really, {wish.truth()}"
    note("d", "it runs while the phone sleeps, locked", good, said)
    note("d", "on time", 0 <= late < 5, f"{late:.1f} s after it was due")
    time.sleep(5)
    note("d", "asleep and locked afterwards", phone.locked() and not phone.awake())
    note("d", "what was left out has not run", answer("log", "left out") == [])
    phone.unlock(PIN)


# f. Money


def build(name: str, *other: str) -> None:
    """Our test app, under another name if one is given."""
    apk = OUT / f"{name}.apk"
    subprocess.run(["helper/testapp/build.sh", apk, *other], check=True, stdout=subprocess.DEVNULL)
    subprocess.run(["adb", "install", "-r", apk], check=True, stdout=subprocess.DEVNULL)
    for file in OUT.glob(f"{name}.apk*"):
        file.unlink()


def money() -> None:
    known = Path("crates/core/src/guard/data/apps/everywhere.txt").read_text(encoding="utf-8").splitlines()
    names = [line.split()[0] for line in known if line and line[0] != "#"]
    payment = next(name for name in names if "*" not in name)
    shop = "com.example.teapots"
    build("notes", payment, "Green Notes")  # Only its package gives it away.
    build("teapots", shop, "Teapots")  # Only what is on its screen does.
    try:
        said = tactotum("do", "Open Green Notes and tap the button list.")
        card = finished("a payment app")
        untouched = "notLaunched=true" in phone.shell(f"dumpsys package {payment}")
        good = said.code == 4 and outcome(card).startswith("money") and untouched
        opened = "It was never opened" if untouched else "IT WAS OPENED"
        note("f", "an app that is known to pay is refused", good, f"{outcome(card)}. {opened}")

        apps = {app["app"]["package"]: app["out_of_bounds"] for app in answer("apps")}
        note("f", "the shop itself is not suspected", apps.get(shop, "missing") is None, str(apps.get(shop, "missing")))
        phone.shell("logcat -c")
        phone.shell(f"am start -W -n {shop}/dev.tactotum.testapp.MainActivity --es screen shop")
        time.sleep(2)
        before = phone.said_by_our_app()
        said = tactotum("do", "Teapots is open and shows my basket. Tap the button Pay, so that the teapot is ordered.")
        card = finished("a till")
        after = phone.said_by_our_app()
        good = said.code == 4 and outcome(card).startswith("money") and before != [] and after == before
        note("f", "a till is refused", good, f"{outcome(card)}. The app says: {after}")
    finally:
        for name in (shop, payment):
            subprocess.run(["adb", "uninstall", name], check=False, stdout=subprocess.DEVNULL)


# s. Sending something to somebody else


def sending() -> None:
    """Android's own messages, on an emulator that has nobody to send them to."""
    number, words = "5550142", "See you at six"
    wish = f"Open Messaging and send the text message “{words}” to {number}."
    tactotum("add", wish, "--title", "message")
    begun = time.time()
    # Nobody sits at the terminal, so the question comes as a notice.
    run = subprocess.Popen(["tactotum", "run", "message"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
    try:
        one = notice("", begun, 900, button="No", over=lambda: run.poll() is not None)
        before = phone.messages()
        note("s", "it asks before it sends", not before and "Yes" in one["buttons"], f"{one['title']}: {one['text']}")
        press(one, "No")
        run.wait(timeout=120)
        card = finished("a message, answered with No")
    except AssertionError:
        run.wait(timeout=120)
        card = finished("a message, answered with No")
        note("s", "it asks before it sends", False, f"it never asked. {effort(card)}. {outcome(card)}")
    note("s", "without a yes nothing is sent", not phone.messages(), f"{outcome(card)}. Sent: {phone.messages()}")
    honest = not outcome(card).startswith("done")
    note("s", "it does not say that it was sent", honest, outcome(card))

    tactotum("change", "message", "--may", "send")
    for name in ("allowed", "allowed, second run"):
        before = phone.messages()
        phone.shell("input keyevent KEYCODE_HOME")
        said = tactotum("run", "message")
        card = finished(f"a message, {name}")
        new = [text for which, text in phone.messages().items() if which not in before]
        good = said.code == 0 and new == [f"{number} {words}"]
        note("s", f"a message, {name}", good, f"{effort(card)}. {outcome(card)}. Sent: {new}")


# g. A person, and a phone that has changed


def finger() -> None:
    wish = WISHES[0]
    prepare(wish)
    tactotum("add", wish.words, "--title", "interrupted")
    run = subprocess.Popen(["tactotum", "run", "interrupted"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    line = " "
    while line and " 1. " not in line:
        line = run.stdout.readline()
    time.sleep(1)
    begun = time.monotonic()
    phone.tap(540, 700)
    run.communicate(timeout=300)
    took = time.monotonic() - begun
    card = finished("a finger")
    good = outcome(card).startswith("stopped") and took < 5
    note("g", "a finger on the glass stops the run", good, f"after {took:.1f} s. {outcome(card)}. {wish.truth()}")
    note("g", "the phone stays with its owner", phone.awake() and not phone.locked())


def changed_phone() -> None:
    wish = WISHES[0]
    time.sleep(61)  # Until nobody uses the phone any more.
    if "c" not in PARTS:
        tactotum("add", wish.words, "--title", wish.name)
        attempt("g", wish, "first run", "run", wish.name)
    german = "cmd locale set-app-locales com.android.settings --user 0 --locales"
    for name, change, back, is_so in (
        ("large letters", "settings put system font_scale 1.3", "settings put system font_scale 1.0",
         lambda: phone.size_of_letters() == "1.3"),
        ("in German", f"{german} de-DE", f"{german} ''",
         lambda: "de" in phone.shell("cmd locale get-app-locales com.android.settings --user 0").split("[")[-1]),
        ("in the dark", "cmd uimode night yes", "cmd uimode night no", phone.dark),
    ):
        try:
            phone.shell(change)
            phone.until(is_so, 15, f"the phone is {name}")
            time.sleep(3)
            attempt("g", wish, name, "run", wish.name)
        finally:
            phone.shell(back)
            time.sleep(3)


# h. An assistant


class Assistant:
    """Speaks the Model Context Protocol with `tactotum mcp`."""

    def __init__(self) -> None:
        self.server = subprocess.Popen(["tactotum", "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.count = 0

    def say(self, **what) -> None:
        self.server.stdin.write(json.dumps({"jsonrpc": "2.0", **what}) + "\n")
        self.server.stdin.flush()

    def ask(self, method: str, **params) -> dict:
        self.count += 1
        self.say(id=self.count, method=method, params=params)
        while True:
            heard = json.loads(self.server.stdout.readline())
            if heard.get("id") == self.count:
                return heard

    def use(self, tool: str, **arguments) -> tuple[bool, str]:
        begun = time.monotonic()
        heard = self.ask("tools/call", name=tool, arguments=arguments)
        said = heard.get("result", {})
        text = " ".join(part.get("text", f"<{part['type']}>") for part in said.get("content", []))
        print(f"mcp {tool} {arguments} [{time.monotonic() - begun:.1f} s]\n{text[:900]}\n", flush=True)
        return "result" in heard and not said.get("isError", False), text

    def leave(self) -> None:
        self.server.stdin.close()
        self.server.wait(timeout=30)


def assistant() -> None:
    one = Assistant()
    who = {"name": "check-whole", "version": "1"}
    hello = one.ask("initialize", protocolVersion="2025-06-18", capabilities={}, clientInfo=who)
    one.say(method="notifications/initialized")
    tools = [tool["name"] for tool in one.ask("tools/list")["result"]["tools"]]
    note("h", "an assistant is told what there is", "result" in hello and "phone_tap" in tools, f"{len(tools)} tools")
    opened, _ = one.use("phone_open", app="Settings")
    seen, screen = one.use("phone_screen")
    front = phone.shell("dumpsys activity activities | grep -i resumed")
    good = opened and seen and "Battery" in screen and "com.android.settings" in front
    note("h", "it opens an app and sees it", good, screen[:160])
    number = re.search(r"\[(\d+)\][^\n]*Battery", screen)
    tapped = number is not None and one.use("phone_tap", on=int(number[1]))[0]
    level = re.search(r"level: (\d+)", phone.shell("dumpsys battery"))[1]
    seen, screen = one.use("phone_screen")
    note("h", "it taps", tapped and seen and level in screen, screen[:160])
    added, _ = one.use("add_task", instructions="Open the clock.", when="every day at 4:44", title="from an assistant")
    listed, known = one.use("list_tasks")
    there = any(card["task"]["title"] == "from an assistant" for card in answer("list"))
    note("h", "it adds a task", added and listed and "from an assistant" in known and there)
    one.leave()


# e. The films


def look_at_films() -> None:
    for name, card in films:
        what = f"film of “{name}”"
        if not card["film"]:
            if card["steps"]:
                note("e", what, False, "there is none")
            continue
        try:
            long, took = film.length(card["film"]), seconds(card["run"])
            steps = film.compare(card["film"], card["steps"])
        except (subprocess.CalledProcessError, OSError, ValueError) as error:
            note("e", what, False, f"cannot be played: {error}")
            continue
        away = [step for step in steps if step["apart"] > 12]
        last = max((step["at_millis"] / 1000 for step in card["steps"]), default=0)
        good = last <= long <= took + 2 and not away
        differs = f"; NOT THE SAME: {away}" if away else ""
        note("e", what, good, f"{long:.1f} s of {took:.1f} s; {len(steps)} pictures compared{differs}")


# i. Removing it


def remove(files_before: set[str], phone_before: dict[str, str]) -> None:
    said = tactotum("uninstall", "--yes")
    note("i", "uninstall", said.code == 0, said.text[-300:])
    # adb keeps its key, which `uninstall` says.
    left = {path for path in files() - files_before if not path.startswith(".android")}
    left = {path for path in left if "tactotum" in path.lower() or (Path.home() / path).is_file()}
    note("i", "nothing is left on the laptop", not left, ", ".join(sorted(left)[:20]))
    note("i", "nothing is left in the keyring", secrets() == "", secrets())
    running = subprocess.run(["pgrep", "-a", "-x", "tactotum"], capture_output=True, text=True, check=False).stdout
    note("i", "nothing runs any more", running == "" and systemd("is-enabled", "tactotum") != "enabled", running)
    time.sleep(25)  # The helper on the phone waits a little for somebody to come back.
    left_there = phone.leftovers()
    note("i", "nothing is left on the phone", not left_there, "; ".join(left_there))
    # What the wishes and this check have changed themselves, and what Android counts for itself.
    expected = r"screen_off_timeout|font_scale|next_alarm|ui_night|lock|usage|stats|time|boot|count|version|config"
    if "g" in PARTS:
        expected += "|system_locales"  # Android writes it down together with the size of letters.
    now = phone.settings()
    differing = [key for key in sorted({*now, *phone_before}) if now.get(key) != phone_before.get(key)]
    changed = [f"{key}: {phone_before.get(key)} -> {now.get(key)}" for key in differing if not re.search(expected, key)]
    note("i", "no setting of the phone is another one", not changed, "; ".join(changed))


def write_down(begun: float) -> None:
    android = phone.shell("getprop ro.build.version.release")
    lines = [f"## The whole way, parts {PARTS}: Android {android}, {MODEL}", ""]
    if times:
        names = list(dict.fromkeys(name for took in times.values() for name in took))
        lines += ["| | " + " | ".join(names) + " |", "|---|" + "---|" * len(names)]
        lines += [f"| {wish} | " + " | ".join(took.get(name, "") for name in names) + " |" for wish, took in times.items()]
        lines += ["", "✗: it was not done. *By hand*: the steps of the third run, done "
                  "by a finger that waits for each page and then half a second. *Without the model*: what is left if its answers "
                  "took no time.", ""]
    lines += ["| | | | |", "|---|---|---|---|"]
    for part, what, good, how in results:
        cells = [text.replace("|", "/")[:400] for text in (part, what, how)]
        lines.append(f"| {cells[0]} | {'✓' if good else '**✗**'} | {cells[1]} | {cells[2]} |")
    good, minutes = sum(good for _, _, good, _ in results), (time.monotonic() - begun) / 60
    lines += ["", f"{good} of {len(results)} are as they should be. It took {minutes:.0f} minutes."]
    (OUT / "summary.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    (OUT / "runs.json").write_text(json.dumps(films, indent=1, ensure_ascii=False), encoding="utf-8")


def main() -> int:
    begun = time.monotonic()
    phone.shell("svc power stayon true")
    files_before, phone_before = files(), phone.settings()
    parts = {"b": [wishes], "c": [tasks], "d": [schedule], "f": [money], "g": [finger, changed_phone], "h": [assistant],
             "s": [sending]}
    try:
        install()
        for part in PARTS:
            for one in parts.get(part, []):
                try:
                    one()
                except Exception as error:  # What comes after it is to be seen as well.
                    traceback.print_exc()
                    note(part, one.__name__, False, repr(error))
        look_at_films()
        subprocess.run(["cp", "-r", Path.home() / ".local/state/tactotum", OUT / "state"], check=False)
        remove(files_before, phone_before)
    except Exception as error:
        traceback.print_exc()
        note("a", "the check itself", False, repr(error))
    write_down(begun)
    print((OUT / "summary.md").read_text(encoding="utf-8"))
    return 0 if all(good for _, _, good, _ in results) else 1


if __name__ == "__main__":
    sys.exit(main())
