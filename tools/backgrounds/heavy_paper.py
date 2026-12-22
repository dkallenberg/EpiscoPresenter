#!/usr/bin/env python3
"""Draw the built-in heavy-paper backgrounds for a reading's text
(ui/backgrounds/paper/): fresh cream cotton stock, small flat ridges running
mostly across, faint fibres, evenly lit from above.

* heavy-paper.webp      the sanctuary, full screen, for dark text.
* heavy-paper-bar.webp  the stream: the same paper across the lower third;
                        above it is transparent (the key colour shows).

    python3 tools/backgrounds/heavy_paper.py [out_dir]

Needs Pillow and NumPy.
"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
W, H, BAR_TOP = 1920, 1080, 633
rng = np.random.default_rng(1549)

def gauss(shape, rx, ry, angle=0.0):
    """Smooth noise with an oval grain (rx along `angle`, ry across it)."""
    h, w = shape[0] + 256, shape[1] + 256
    fy, fx = np.fft.fftfreq(h)[:, None], np.fft.rfftfreq(w)[None]
    u, v = fx * np.cos(angle) + fy * np.sin(angle), fy * np.cos(angle) - fx * np.sin(angle)
    f = np.fft.rfft2(rng.standard_normal((h, w))) * np.exp(-2 * np.pi**2 * ((u * rx)**2 + (v * ry)**2))
    a = np.fft.irfft2(f, s=(h, w))[128:128 + shape[0], 128:128 + shape[1]]
    return (a - a.mean()) / a.std()

def warp(a, dx, dy):
    h, w = a.shape
    y, x = np.mgrid[0:h, 0:w].astype(float)
    x, y = np.clip(x + dx, 0, w - 1.001), np.clip(y + dy, 0, h - 1.001)
    i, j = y.astype(int), x.astype(int); v, u = y - i, x - j
    return (a[i, j] * (1-u) + a[i, j+1] * u) * (1-v) + (a[i+1, j] * (1-u) + a[i+1, j+1] * u) * v

def fibres(h, w, n, lo, hi, width):
    s = 2
    m = Image.new("L", (w * s, h * s), 0); d = ImageDraw.Draw(m)
    for _ in range(n):
        x, y = rng.random() * w * s, rng.random() * h * s
        t = rng.normal(0, .55) if rng.random() < .8 else rng.random() * np.pi
        bend = rng.normal(0, .05); pts = [(x, y)]
        for _ in range(int(rng.uniform(lo, hi))):
            t += bend + rng.normal(0, .06); x += 4 * np.cos(t); y += 4 * np.sin(t); pts.append((x, y))
        d.line(pts, fill=int(rng.uniform(70, 255)), width=width)
    return np.asarray(m.filter(ImageFilter.GaussianBlur(.8)).resize((w, h), Image.LANCZOS)) / 255.

def paper(h=H, w=W):
    s = (h, w)
    # The felt's marks: small flat ridges at several sizes, each shaded by
    # its slope to the light, the finest the strongest.
    relief = np.zeros(s)
    for rx, ry, amt in ((1.3, .7, 1.35), (2.6, 1.1, 1.1), (5.5, 2.1, .8), (10, 3.8, .55), (20, 8, .35)):
        for slant in (.32, -.3):
            z = gauss(s, rx, ry, slant)
            gy, gx = np.gradient(z)
            q = gy + .3 * gx
            relief += amt * q / q.std() / 1.41
    relief = warp(relief, 2.5 * gauss(s, 9, 7), 1.6 * gauss(s, 9, 7))
    f = fibres(h, w, 5000, 5, 16, 2)         # fibres pressed into the surface
    fy = np.gradient(f)[0]; relief += .55 * fy / fy.std()
    relief /= relief.std()
    relief *= 1 + .12 * gauss(s, 60, 40)
    relief = np.where(relief < 0, relief * 1.12, relief * .92)
    g = 3.1 * np.clip(relief, -4, 3.2) + 1.1 * gauss(s, .6, .5)
    g += .75 * gauss(s, 9, 5) + .55 * gauss(s, 25, 14) + .45 * gauss(s, 60, 40) + .4 * gauss(s, 150, 100)
    # Lit from above: brightest at the top middle, a little warmer below.
    x, y = np.linspace(-1, 1, w)[None, :], np.linspace(0, 1, h)[:, None]
    fall = -5.0 * np.abs(x)**2.2 - 9.5 * y**1.5
    img = np.array([245, 239, 226.8]) + (g + fall)[..., None] * np.array([1, 1, 1.05])
    # Pulp: warmth that varies in soft patches.
    img += (.9 * gauss(s, 28, 12) + .5 * gauss(s, 90, 50))[..., None] * np.array([.12, 0, -.2])
    # A few stray tan fibres and the odd fleck.
    img -= fibres(h, w, 150, 5, 18, 2)[..., None] * np.array([26, 34, 40])
    img -= fibres(h, w, 14, 1, 3, 3)[..., None] * np.array([60, 66, 66])
    return np.clip(img, 0, 255)

out = Path(sys.argv[1] if len(sys.argv) > 1 else "ui/backgrounds/paper"); out.mkdir(parents=True, exist_ok=True)
full = paper()
Image.fromarray(full.round().astype("uint8")).save(out / "heavy-paper.webp", quality=97, method=6)
# The stream's bar: the same sheet, opaque with a clean edge so it keys out.
strip = full[:H - BAR_TOP].copy()
strip[:3] = [168, 156, 134]
strip[3:9] *= np.linspace(.94, 1, 6)[:, None, None]
bar = np.zeros((H, W, 4), "uint8")
bar[BAR_TOP:, :, :3] = strip.round(); bar[BAR_TOP:, :, 3] = 255
Image.fromarray(bar).save(out / "heavy-paper-bar.webp", quality=97, method=6)
