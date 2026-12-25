"""What the plays of beasts, creatures, nature, secrets and years share. A play moves everything at once, so it is written with
a key at every second or third frame, and then the keys nobody needs are taken out again: a play stays under 64 KB and the
drawer does not have to know in advance when each thing moves."""
import json

import numpy as np

from space import *  # noqa: F403

LINEAR = {"o": {"x": [0.167], "y": [0.167]}, "i": {"x": [0.833], "y": [0.833]}}
# How far a value may be from where it was drawn: pixels, degrees, per cent.
TOL = {"p": 0.35, "r": 0.2, "s": 0.3, "o": 1.5, "path": 0.55, "end": 1.2, "c": 0.012, "w": 0.3}


def every(t, calm, play=3):
    """The `step` of a motion: `calm` as it was in the other acts, every `play`-th frame in the play."""
    return [*range(0, END, play), END] if t.plays or t.again else calm


def thrift(t, tol=1.0, rough=None):
    """Call it first in a drawer that plays. `tol`: more than 1 is coarser; `rough`: (a, b), between these frames everything
    is too fast to be seen closely, and paths are written in whole pixels."""
    if not (t.plays or t.again):
        return
    plain, kept = t.lottie, []

    def lottie():
        if not kept:
            doc = plain()
            for l in doc["layers"]:
                _walk(l, tol, rough)
            kept.append(json.dumps(doc))
        return json.loads(kept[0])
    t.lottie = lottie


def _walk(o, tol, rough, kind="path"):
    if isinstance(o, list):
        for x in o:
            _walk(x, tol, rough, kind)
        return
    if not isinstance(o, dict):
        return
    if o.get("a") == 1 and isinstance(o.get("k"), list):
        o["k"] = _thin(o["k"], TOL[kind] * tol, rough if kind == "path" else None)
        return
    for name, x in o.items():
        if name in ("ks", "pt") and isinstance(x, dict) and "k" in x:
            _walk(x, tol, rough, "path")
        elif name in ("s", "e") and o.get("ty") in ("gf", "gs"):
            _walk(x, tol, rough, "end")
        elif isinstance(x, (dict, list)):
            _walk(x, tol, rough, name if name in TOL else kind)


def _row(s):
    if not isinstance(s[0], dict):
        return np.asarray(s, float)
    v = np.asarray(s[0]["v"], float)
    return np.concatenate([v, v + np.asarray(s[0]["i"], float), v + np.asarray(s[0]["o"], float)]).ravel()


def _thin(keys, tol, rough):
    rows = [_row(k["s"]) for k in keys]
    straight = [k.get("o") == LINEAR["o"] and k.get("i") == LINEAR["i"] for k in keys]
    keep, i, n = [0], 0, len(keys)
    while i < n - 1:
        best = i + 1
        if straight[i]:
            for j in range(i + 2, n):
                if not straight[j - 1]:
                    break
                a, b = keys[i]["t"], keys[j]["t"]
                if any(np.abs(rows[i] + (rows[j] - rows[i]) * (keys[m]["t"] - a) / (b - a) - rows[m]).max() > tol for m in range(i + 1, j)):
                    break
                best = j
        keep.append(best)
        i = best
    out = [keys[i] for i in keep]
    if rough:
        for k in out:
            if rough[0] < k["t"] < rough[1] and isinstance(k["s"][0], dict):
                p = k["s"][0]
                k["s"] = [{"c": p["c"], **{q: [[round(x) for x in v] for v in p[q]] for q in "vio"}}]
    return out


def spun(t0, t1, total, up=12, down=24):
    """`total` (degrees, a way) between two frames: it gathers speed for `up` frames, keeps it, and runs down for `down`."""
    far = [0.0]
    for f in range(END):
        far.append(far[-1] + smooth((f + 0.5 - t0) / up) * (1 - smooth((f + 0.5 - t1 + down) / down)))

    def at(f):
        f = clamp(f, 0, END)
        i = min(int(f), END - 1)
        return total * lerp(far[i], far[i + 1], f - i) / far[-1]
    return at


def keyed2(*keys):
    """`keyed` for a point: (frame, (x, y)[, ease])."""
    x, y = (keyed(*[(k[0], k[1][i], *k[2:]) for k in keys]) for i in (0, 1))
    return lambda f: (x(f), y(f))
