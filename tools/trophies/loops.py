"""How well each loop closes: its last frame against its first, beside its usual step.

    py -3.12 tools\\trophies\\loops.py [OUT.png]      the worst ones side by side in OUT.png
"""
import sys

import numpy as np
from PIL import Image

from sheet import DARK, art, frames, on


def main(out=None):
    rows = []
    for key in art.ALL:
        last, first, next_ = (np.asarray(on(f, DARK), np.float32) for f in frames(art.build(key).data(), (179, 0, 1), 192))
        rows.append((np.abs(last - first).mean(), np.abs(next_ - first).mean(), key, last, first))
    rows.sort(key=lambda r: -r[0])
    for jump, step, key, *_ in rows[:12]:
        print(f"{key}: the seam moves {jump:.2f} of 255, the next frame {step:.2f}")
    if out:
        Image.fromarray(np.vstack([np.hstack([r[3], r[4], np.abs(r[3] - r[4]) * 2]) for r in rows[:6]]).clip(0, 255).astype(np.uint8)).save(out)


if __name__ == "__main__":
    main(*sys.argv[1:])
