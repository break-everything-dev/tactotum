#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["fonttools==4.60.1", "resvg-py==0.6.0"]
# ///
"""Makes the letters, the symbols and the icons in crates/window/assets.

The packages with the letters are fixed by version and checksum. The symbols are cut down to those in SYMBOLS,
whose names `Icon.qml` uses: add one here, run this again, and it writes the list in `Icon.qml` as well. The icons
come from the SVG file that lies beside them.
"""

import hashlib
import io
import json
import re
import tarfile
import urllib.request
from pathlib import Path

import resvg_py
from fontTools import subset
from fontTools.ttLib import TTFont

REGISTRY = "https://registry.npmjs.org"
PROZA = (
    "@expo-google-fonts/proza-libre/-/proza-libre-0.4.0.tgz",
    "32c2af4508b3f1562ee8d4b355add49d65368a4343c4f0a6214d9dd2235bc7de",
)
LUCIDE = (
    "lucide-static/-/lucide-static-1.96.0.tgz",
    "55faf332b704730797ac13af8158324f35ac6e700076f9850c537d342a21ee58",
)

SYMBOLS = """
    arrow-left arrow-up-down ban battery-charging battery-medium bell bookmark calendar-plus check chevron-down
    chevron-right circle circle-alert circle-question-mark clock cloud copy cpu delete download external-link eye
    eye-off film folder-open hand history image info key-round keyboard lock lock-open minus monitor moon
    notebook-pen pause pencil phone-call play plus power refresh-cw rotate-ccw route search send skip-forward
    smartphone square square-stack sun trash-2 triangle undo-2 usb volume-1 volume-2 wifi x
""".split()

WINDOW = Path(__file__).parent.parent / "crates" / "window"
ASSETS = WINDOW / "assets"
FONTS = ASSETS / "fonts"
ICON = WINDOW / "qml" / "controls" / "Icon.qml"
SIZES = (16, 22, 32, 48, 128, 256)


def fetch(package: tuple[str, str]) -> dict[str, bytes]:
    """The files of a package, by their paths in it."""
    path, checksum = package
    with urllib.request.urlopen(f"{REGISTRY}/{path}") as answer:
        content = answer.read()
    if hashlib.sha256(content).hexdigest() != checksum:
        raise SystemExit(f"{path} is not the file that it used to be.")
    with tarfile.open(fileobj=io.BytesIO(content)) as archive:
        files = ((entry.name, archive.extractfile(entry)) for entry in archive)
        return {name.removeprefix("package/"): file.read() for name, file in files if file}


def write(file: Path, content: bytes) -> None:
    file.write_bytes(content)
    print(f"{file.name}: {len(content):,} bytes")


def symbols(package: dict[str, bytes]) -> bytes:
    """Lucide's font with nothing in it but SYMBOLS, under a name of its own."""
    places = json.loads(package["font/codepoints.json"])
    font = TTFont(io.BytesIO(package["font/lucide.ttf"]))
    # Its ligatures, by which names turn into symbols, are damaged, and nobody here needs them.
    del font["GSUB"]
    options = subset.Options(name_IDs=["*"], notdef_outline=True, layout_features=[])
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=[places[name] for name in SYMBOLS])
    subsetter.subset(font)
    # It says that every symbol begins at the very left, and so every symbol would be drawn there.
    for name, (width, _) in font["hmtx"].metrics.items():
        glyph = font["glyf"][name]
        glyph.recalcBounds(font["glyf"])
        font["hmtx"][name] = (width, glyph.xMin)
    for entry in font["name"].names:
        if entry.nameID in (1, 4, 6, 16):
            entry.string = "TactotumSymbols" if entry.nameID == 6 else "Tactotum Symbols"
    result = io.BytesIO()
    font.save(result)
    rows = [f'            "{name}": "\\u{places[name]:04x}"' for name in SYMBOLS]
    if ICON.exists():
        code = ICON.read_text()
        list_of_them = "readonly property var places: ({\n" + ",\n".join(rows) + "\n        })"
        ICON.write_text(re.sub(r"readonly property var places: \(\{.*?\}\)", lambda _: list_of_them, code, flags=re.S))
    return result.getvalue()


def main() -> None:
    FONTS.mkdir(parents=True, exist_ok=True)
    proza, lucide = fetch(PROZA), fetch(LUCIDE)
    for style in ("400Regular", "400Regular_Italic", "500Medium", "600SemiBold"):
        name = f"ProzaLibre_{style}.ttf"
        write(FONTS / name, proza[f"{style}/{name}"])
    write(FONTS / "LICENCE-Proza-Libre-OFL.txt", proza["LICENSE_FONT"])
    write(FONTS / "TactotumSymbols.ttf", symbols(lucide))
    write(FONTS / "LICENCE-Lucide-ISC.txt", lucide["LICENSE"])

    logo = ASSETS / "tactotum.svg"
    for size in SIZES:
        write(ASSETS / f"tactotum-{size}.png", bytes(resvg_py.svg_to_bytes(svg_path=str(logo), width=size, height=size)))


main()
