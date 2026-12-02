#!/usr/bin/env python3
"""Writes the data for the Gear page (website/gear/) into dist/gear/.

Every controller mapping in res/controllers plus the planned entries in
crates/controllers/support.json, each with its brand, model, status, type
and picture: the top-view photo from docs/photos if there is one, else the
Controller Editor drawing that tools/controllers.py wrote for its docs page
(with the numbers taken off). Runs in build.sh after the docs build.

Usage: gear.py <repo root> <website/dist>
"""

import json
import re
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from controllers import Mapping, OwnMapping, slug  # noqa: E402

# Brand labels by name prefix; the rest of the name is the model.
BRANDS = [
    ("Pioneer DJ and AlphaTheta", "Pioneer DJ / AlphaTheta"), ("Pioneer DJ", "Pioneer DJ / AlphaTheta"),
    ("Pioneer", "Pioneer DJ / AlphaTheta"), ("AlphaTheta", "Pioneer DJ / AlphaTheta"),
    ("Native Instruments", "Native Instruments"), ("Traktor", "Native Instruments"),
    ("Allen & Heath", "Allen & Heath"), ("Allen&Heath", "Allen & Heath"),
    ("Allen and Heath", "Allen & Heath"), ("American Audio", "American Audio"),
    ("Keith McMillen Instruments", "Keith McMillen"), ("Klark Teknik", "Klark Teknik (Behringer)"),
    ("DJ TechTools", "DJ TechTools"), ("Denon DJ", "Denon DJ"), ("Denon", "Denon DJ"),
    ("Kontrol DJ", "Kontrol DJ"),
    ("Icon", "Icon Pro Audio"), ("Ion", "ION Audio"), ("MIDI", "Generic MIDI"),
    ("Wireless DJ", "Apps"), ("TrakProDJ", "Apps"),
]
# Traktor names keep their "Traktor".
KEEP_PREFIX = {"Traktor"}

MIXER = re.compile(r"DJM|Xone:K2 - Mixer|\bMX2\b|Kontrol Z\d|\bZ1\b|mixer|DN-X|X1800|X1850", re.I)
KEYS = re.compile(r"Twister|Launchpad|Launch Control|Maschine|Komplete|Keyboard|QuNeo|Push|Fighter|nano"
                  r"|Kontrol F1|Kontrol X1|Circuit|KeyLab|MiniLab|joyMIDI|BCR|CMD Micro|CMD MM|K1/K2"
                  r"|Xone K|Xone:K2 - 2|TEK2|MidiControl|P1-Nano|iControls|for light|Yaeltex|FaderFox"
                  r"|FM-1|MiniMixxx|LPD8|MPD", re.I)

# The drawing's numbers and badges come off; its colours suit the dark tiles.
BADGE = re.compile(r'<circle[^>]*fill="#(?:B69CFF|5b5770)"[^>]*/>')
TEXT = re.compile(r"<text[^>]*>.*?</text>", re.S)


def brand_and_model(name):
    for prefix, label in BRANDS:
        if name.startswith(prefix + " ") or name.startswith(prefix + ":"):
            model = name if prefix in KEEP_PREFIX else name[len(prefix):].lstrip(" :")
            return label, model or name
    first, _, rest = name.partition(" ")
    return first, rest or name


def kind(name):
    if MIXER.search(name):
        return "mixer"
    if KEYS.search(name):
        return "keys"
    return "controller"


def main():
    root, dist = Path(sys.argv[1]), Path(sys.argv[2])
    controllers = root / "res/controllers"
    docs = root / "website/docs"
    figures = docs / "src/content/docs/controllers/figures"
    photos = docs / "photos"
    out = dist / "gear"
    (out / "photos").mkdir(parents=True, exist_ok=True)
    (out / "drawings").mkdir(exist_ok=True)

    support = json.loads((root / "crates/controllers/support.json").read_text())["controllers"]
    status = {c["file"]: c["status"] for c in support if c["file"]}
    featured = {c["file"]: c["featured"] for c in support if c.get("featured") and c["file"]}

    mappings = []
    for path in sorted(list(controllers.glob("*.midi.xml")) + list(controllers.glob("*.hid.xml"))):
        try:
            mappings.append(Mapping(path, None))
        except Exception as e:  # a broken XML file is skipped by the docs too
            print(f"gear: skipping {path.name}: {e}", file=sys.stderr)
    mappings += [OwnMapping(p) for p in sorted(controllers.glob("*.opendj-mapping"))]

    entries = []
    for m in mappings:
        s = slug(m.path)
        brand, model = brand_and_model(m.name)
        pic = ""
        if (photos / f"{s}.webp").exists():
            shutil.copyfile(photos / f"{s}.webp", out / "photos" / f"{s}.webp")
            pic = f"/gear/photos/{s}.webp"
        elif (figures / f"{s}.svg").exists():
            svg = TEXT.sub("", BADGE.sub("", (figures / f"{s}.svg").read_text()))
            (out / "drawings" / f"{s}.svg").write_text(svg)
            pic = f"/gear/drawings/{s}.svg"
        entries.append({
            "name": model, "brand": brand, "status": status.get(m.path.name, "community"),
            "type": kind(m.name), "hid": m.hid, "page": f"/docs/controllers/{s}.html",
            "pic": pic, "guide": (figures / f"{s}.svg").exists(),
            "featured": featured.get(m.path.name, ""),
        })
    for c in support:
        if c["file"]:
            continue
        brand, model = brand_and_model(c["name"])
        entries.append({"name": model, "brand": brand, "status": "planned", "type": kind(c["name"]),
                        "hid": False, "page": "", "pic": "", "guide": False, "featured": ""})

    (out / "gear.json").write_text(json.dumps(entries, separators=(",", ":"), ensure_ascii=False))
    print(f"gear: {len(entries)} controllers, {sum(bool(e['pic']) for e in entries)} with a picture")


if __name__ == "__main__":
    main()
