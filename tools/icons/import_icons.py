"""The window's and the installer's icons, taken from the «with icons» set (MIT).

    py -3.12 -I -X utf8 tools/icons/import_icons.py <withicons.json>

`withicons.json` is the set in Iconify's format:
https://raw.githubusercontent.com/iconify/icon-sets/master/json/withicons.json

`icons.json` beside this file says which drawing each key takes. Every key gets two files, the
line drawing (`assets/icons/<key>.svg`) and the solid one (`assets/icons/fill/<key>.svg`): the
window draws the line, and the solid where something is selected, on or at work. A file no key
names is removed, so the folder holds exactly what `icons.json` lists.

A drawing in `icons.json` is the set's name (`"radio-tower"`), or `"flip-x:NAME"`,
`"flip-y:NAME"`, `"turn-left:NAME"` for a mirrored or turned one (the set has «to the bottom» but
no «to the top»). `own` holds the few signs the set lacks, drawn here on its grid: only
gpui-kit's controls ask for them. `solid` holds our solid twins for the signs whose own solid is
just a thicker line, so the selected one (the Air tab, the RSS section) is told at a glance.
The marks of the copy ranks (`shoot`, `tree`, `grove`, `forest`, `taiga`) are ours in both.

The set's line is 1.75 of its 24 px; ours is 2 (`LINE`): at 16 px on a 125 % screen the thinner
one looks pale beside the text.
"""
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
WINDOW = ROOT / "crates" / "bolttorrent_desktop" / "assets" / "icons"
SETUP = ROOT / "crates" / "bolttorrent_setup" / "assets" / "icons"
LINE = "2"
# how a drawing is turned inside the 24 grid
TURNS = {
    "flip-x": "matrix(-1 0 0 1 24 0)",
    "flip-y": "matrix(1 0 0 -1 0 24)",
    "turn-left": "matrix(0 -1 1 0 0 24)",
}


def svg(body):
    body = re.sub(r'\s*class="[^"]*"', "", body)
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">'
            f"{body}</svg>\n")


def main():
    icons = json.load(open(sys.argv[1], encoding="utf-8"))["icons"]
    table = json.load(open(HERE / "icons.json", encoding="utf-8"))

    def body(drawing, solid):
        turn, _, name = drawing.rpartition(":")
        if name in table["own"] and not (solid and name in table["solid"]):
            width = "2.5" if solid else LINE
            return (f'<path fill="none" stroke="currentColor" stroke-linecap="round" '
                    f'stroke-linejoin="round" stroke-width="{width}" d="{table["own"][name]}"/>')
        if solid:
            b = table["solid"].get(name) or icons[name.removesuffix("-solid") + "-solid"]["body"]
        else:
            b = icons[name]["body"].replace('stroke-width="1.75"', f'stroke-width="{LINE}"')
        return f'<g transform="{TURNS[turn]}">{b}</g>' if turn else b

    want = {}
    for key, drawing in table["window"].items():
        want[WINDOW / f"{key}.svg"] = svg(body(drawing, False))
        want[WINDOW / "fill" / f"{key}.svg"] = svg(body(drawing, True))
    for key, drawing in table["setup"].items():
        solid = drawing.endswith("-solid")
        want[SETUP / f"{key}.svg"] = svg(body(drawing.removesuffix("-solid"), solid))
    for d in (WINDOW, WINDOW / "fill", SETUP):
        for f in d.glob("*.svg"):
            if f not in want:
                f.unlink()
    for f, text in want.items():
        f.write_text(text, encoding="utf-8", newline="\n")

    seen = {}
    for key, drawing in table["window"].items():
        seen.setdefault(drawing, []).append(key)
    print(len(table["window"]), "keys,", len(want), "files")
    for drawing, keys in seen.items():
        if len(keys) > 1:
            print("  one drawing, several keys:", drawing, keys)


main()
