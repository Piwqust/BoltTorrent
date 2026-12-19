"""Check every frame for clipping, sudden loss of the subject and flashes.

    py -3.12 edges.py            every trophy whose edge pixels are drawn on in some frame

Measure the silhouette using opaque pixels, so a glow cannot hide a missing object.
The flash check looks for pixels which change sharply and immediately change back.
"""
import os
import sys

import numpy as np
from rlottie_python import LottieAnimation

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import art  # noqa: E402
from kit import END  # noqa: E402

SIZE, LIMIT = 256, 24


def inspect(data):
    a = LottieAnimation.from_data(data.decode())
    out = {}
    area, samples = [], []
    for t in range(END):
        image = a.render_pillow_frame(frame_num=t, width=SIZE, height=SIZE).convert("RGBA")
        alpha = np.asarray(image)[..., 3]
        area.append(np.count_nonzero(alpha > 160))
        # rlottie gives premultiplied colours. Downsample before measuring to
        # avoid counting moving antialiased edges as flickering highlights.
        samples.append(np.asarray(image.convert("RGB").resize((96, 96)), dtype=np.int16))
        for side, line in (("top", alpha[0]), ("bottom", alpha[-1]), ("left", alpha[:, 0]), ("right", alpha[:, -1])):
            v = int(line.max())
            if v > out.get(side, (0, 0))[0]:
                out[side] = (v, t)
    for side, (v, t) in out.items():
        if v > LIMIT:
            yield f"{side} alpha {v} at frame {t}"
    smallest = int(np.argmin(area))
    if not area[smallest] or area[smallest] < np.median(area) * 0.6:
        yield f"silhouette collapses at frame {smallest}"
    flash = []
    for t, frame in enumerate(samples):
        before, after = samples[t - 1], samples[(t + 1) % END]
        changed = np.minimum(abs(frame - before), abs(frame - after)).max(axis=2) > 58
        restored = abs(before - after).max(axis=2) < 16
        flash.append(np.mean(changed & restored))
    # Flag a single-frame reversal over more than one percent of the canvas.
    if max(flash) > 0.01:
        yield f"check flash at frame {np.argmax(flash)} ({max(flash):.2%})"


if __name__ == "__main__":
    bad = 0
    for key in art.ALL:
        got = list(inspect(art.build(key).data()))
        if got:
            bad += 1
            print(f"{key:15}", "  ".join(got))
    print(f"{bad} of {len(art.ALL)} need review ({len(art.ALL) * END} frames)")
    sys.exit(bool(bad))
