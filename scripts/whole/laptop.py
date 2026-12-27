"""The laptop: Tactotum as its owner calls it, the notices of the desktop, and what lies in the home folder."""

import json
import os
import re
import subprocess
import time
from dataclasses import dataclass
from pathlib import Path

HOME = Path.home()
OUT = Path(os.environ["OUT"])
NOTICES = OUT / "notices.jsonl"


@dataclass
class Said:
    code: int
    text: str
    seconds: float


def tactotum(*words: str, stdin: str = "", timeout: float = 1200) -> Said:
    """Calls the command like a person with a shell would, and writes down what was said."""
    begun = time.monotonic()
    call = subprocess.run(["tactotum", *words], input=stdin, capture_output=True, text=True, timeout=timeout, check=False)
    said = Said(call.returncode, (call.stdout + call.stderr).strip(), time.monotonic() - begun)
    shown = " ".join(f'"{word}"' if " " in word else word for word in words)
    if "--json" not in words:
        print(f"$ tactotum {shown}\n{said.text}\n[{said.code}, {said.seconds:.1f} s]\n", flush=True)
    return said


def answer(*words: str):
    said = tactotum("--json", *words)
    if said.code != 0:
        raise AssertionError(f"tactotum {' '.join(words)}: {said.text}")
    return json.loads(said.text)


def last_run() -> dict:
    return answer("log", "last")


def notices() -> list[dict]:
    if not NOTICES.exists():
        return []
    return [json.loads(line) for line in NOTICES.read_text(encoding="utf-8").splitlines()]


def notice(about: str, since: float, wait: float, button: str = "", over=lambda: False) -> dict:
    """Waits for a notice with this in its title, and with this button if one is named. Gives up as soon as
    it is `over`."""
    end = time.monotonic() + wait
    while True:
        for one in notices():
            fits = "title" in one and about in one["title"] and (not button or button in one["buttons"])
            if fits and one["at"] >= since:
                return one
        if over() or time.monotonic() > end:
            raise AssertionError(f"no notice about {about}{button} within {wait:.0f} seconds; there were {notices()}")
        time.sleep(0.2)


def press(one: dict, button: str) -> None:
    where = ["org.freedesktop.Notifications", "/org/freedesktop/Notifications", "dev.tactotum.Check", "Press", "us"]
    subprocess.run(["busctl", "--user", "call", *where, str(one["id"]), button], check=True, stdout=subprocess.DEVNULL)


def systemd(*words: str) -> str:
    call = subprocess.run(["systemctl", "--user", *words], capture_output=True, text=True, check=False)
    return call.stdout.strip()


def files() -> set[str]:
    """Everything in the places where programs put things."""
    places = [HOME / name for name in (".config", ".local", ".cache", ".android")]
    found = [path for place in places if place.exists() for path in place.rglob("*")]
    return {str(path.relative_to(HOME)) for path in found}


def secrets() -> str:
    """What the keyring holds for us. `secret-tool` prints the values to its output, so only the labels are taken."""
    call = subprocess.run(["secret-tool", "search", "--all", "application", "tactotum"], capture_output=True, text=True, check=False)
    return "\n".join(line for line in (call.stdout + call.stderr).splitlines() if line.startswith("label"))


def model_seconds(begun: float, ended: float) -> float:
    """How long the model took for its answers between two moments, as Ollama has noted it."""
    text = Path(os.environ["OLLAMA_LOG"]).read_text(encoding="utf-8", errors="replace")
    units = {"m": 60.0, "s": 1.0, "ms": 0.001, "µs": 0.000001}
    total = 0.0
    for day, took in re.findall(r"\[GIN\] (\S+ - \S+) \| +200 \| +(\S+) \|.*?/api/chat", text):
        at = time.mktime(time.strptime(day, "%Y/%m/%d - %H:%M:%S"))
        if begun <= at <= ended + 1:
            total += sum(float(number) * units[unit] for number, unit in re.findall(r"([\d.]+)(ms|µs|m|s)", took))
    return total
