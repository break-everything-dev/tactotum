"""Whether a film shows what has happened. Looks with ffmpeg, which is not ours."""

import json
import subprocess
from pathlib import Path

WIDTH, HEIGHT, RATE = 54, 114, 5


def length(film: str) -> float:
    """In seconds. Fails if a player could not play it."""
    ask = ["ffprobe", "-v", "error", "-show_entries", "format=duration:stream=codec_name,width,height", "-of", "json", film]
    about = json.loads(subprocess.run(ask, capture_output=True, text=True, check=True).stdout)
    return float(about["format"]["duration"])


def _pictures(source: str, *how: str) -> list[bytes]:
    """Small and grey: what matters is which page it is."""
    ask = ["ffmpeg", "-v", "error", "-i", source, "-vf", ",".join([*how, f"scale={WIDTH}:{HEIGHT}", "format=gray"])]
    raw = subprocess.run([*ask, "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
    size = WIDTH * HEIGHT
    return [raw[at : at + size] for at in range(0, len(raw) - size + 1, size)]


def _apart(one: bytes, other: bytes) -> float:
    """How much two pictures differ, from 0 to 255. The clock in the upper margin does not count."""
    start = WIDTH * 6
    return sum(abs(a - b) for a, b in zip(one[start:], other[start:])) / (len(one) - start)


def compare(film: str, steps: list[dict]) -> list[dict]:
    """For each step with a picture: how well the film fits it around that time, and when it fits best."""
    frames = _pictures(film, f"fps={RATE}")
    found = []
    for step in steps:
        picture = Path(film).parent / f"step-{step['number']:03}.jpg"
        if not step["picture"] or not picture.exists() or not frames:
            continue
        wanted = _pictures(str(picture))[0]
        apart = [_apart(frame, wanted) for frame in frames]
        at = min(int(step["at_millis"] / 1000 * RATE), len(frames) - 1)
        near = apart[max(0, at - RATE) : at + RATE + 1]  # A second before to a second after.
        best = min(range(len(apart)), key=apart.__getitem__)
        found.append({"step": step["number"], "at": at / RATE, "apart": round(min(near), 1),
                      "best": round(apart[best], 1), "best_at": best / RATE})
    return found
