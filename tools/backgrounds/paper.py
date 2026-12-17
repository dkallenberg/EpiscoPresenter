#!/usr/bin/env python3
"""Draw the built-in old-paper backgrounds for a reading's text
(ui/backgrounds/paper/):

* paper.webp      the sanctuary: aged parchment, full screen, for dark text
                  in the `centered` text area (x 3.6–96.4 %, y 12.5–87.5 %).
* paper-bar.webp  the stream: the same paper across the lower third, under
                  the `bottom_bar` text area (y 62.2–94.1 %); above it is
                  transparent, so the key colour (the camera) shows.

    python3 tools/backgrounds/paper.py [out_dir]

Needs Pillow.
"""

import random
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

W, H = 1920, 1080
BASE = (236, 222, 186)   # parchment
DARK = (176, 140, 88)    # aged edges and stains
BAR_TOP = 633            # the bar's top edge, as the built-in bottom bar's bricks


def noise(w, h, scale, rand):
    """Smooth value noise: random pixels enlarged and blurred."""
    sw, sh = max(2, w // scale), max(2, h // scale)
    small = Image.new("L", (sw, sh))
    small.putdata([int(rand.random() * 255) for _ in range(sw * sh)])
    return small.resize((w, h), Image.BICUBIC).filter(ImageFilter.GaussianBlur(scale / 3))


def parchment(w, h, rand, vignette=True):
    img = Image.new("RGB", (w, h), BASE)
    dark = Image.new("RGB", (w, h), DARK)
    # Mottling at three scales.
    m = Image.blend(noise(w, h, 240, rand), noise(w, h, 60, rand), 0.4)
    m = Image.blend(m, noise(w, h, 12, rand), 0.25)
    m = m.point(lambda v: max(0, min(255, int((v - 110) * 0.55))))
    img = Image.composite(dark, img, m)
    # Fibres: faint short strokes.
    fib = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(fib)
    for _ in range(w * h // 900):
        x, y = rand.random() * w, rand.random() * h
        dx, dy = (rand.random() - 0.5) * 40, (rand.random() - 0.5) * 10
        d.line([(x, y), (x + dx, y + dy)], fill=int(20 + rand.random() * 30), width=1)
    img = Image.composite(dark, img, fib.filter(ImageFilter.GaussianBlur(0.7)))
    # A few faint stains.
    st = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(st)
    for _ in range(5):
        cx, cy, r = rand.random() * w, rand.random() * h, 60 + rand.random() * 160
        d.ellipse([cx - r, cy - r * 0.7, cx + r, cy + r * 0.7], outline=40, width=6)
        d.ellipse([cx - r, cy - r * 0.7, cx + r, cy + r * 0.7], fill=10)
    img = Image.composite(dark, img, st.filter(ImageFilter.GaussianBlur(8)))
    # Fine grain.
    grain = Image.effect_noise((w, h), 10).point(lambda v: v // 6)
    img = ImageChops.subtract(img, Image.merge("RGB", [grain] * 3))
    if vignette:
        # Darker, burnt edges.
        v = Image.new("L", (w, h), 0)
        ImageDraw.Draw(v).rectangle([0, 0, w, h], outline=255, width=1)
        edge = Image.new("L", (w, h), 255)
        ImageDraw.Draw(edge).rounded_rectangle([w * 0.05, h * 0.07, w * 0.95, h * 0.93], radius=80, fill=0)
        edge = edge.filter(ImageFilter.GaussianBlur(min(w, h) * 0.09))
        edge = ImageChops.multiply(edge, noise(w, h, 80, rand).point(lambda x: 140 + x // 2))
        img = Image.composite(Image.new("RGB", (w, h), (120, 84, 44)), img, edge.point(lambda x: int(x * 0.8)))
    return img


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "ui/backgrounds/paper")
    out.mkdir(parents=True, exist_ok=True)
    rand = random.Random("paper")
    parchment(W, H, rand).save(out / "paper.webp", "WEBP", quality=90, method=6)

    bar_h = H - BAR_TOP
    paper = parchment(W, bar_h, random.Random("paper-bar"), vignette=False)
    # Darken toward the top and bottom edges of the strip.
    shade = Image.new("L", (W, bar_h), 0)
    d = ImageDraw.Draw(shade)
    for y in range(bar_h):
        t = min(y, bar_h - y) / 50
        d.line([(0, y), (W, y)], fill=int(max(0, 1 - t) * 120))
    paper = Image.composite(Image.new("RGB", (W, bar_h), (120, 84, 44)), paper, shade)
    # A clean, opaque edge: anything half-transparent over the key colour
    # would not key out.
    ImageDraw.Draw(paper).line([(0, 1), (W, 1)], fill=(110, 76, 38), width=4)
    img = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    img.paste(paper, (0, BAR_TOP))
    img.save(out / "paper-bar.webp", "WEBP", quality=90, method=6)
    print("wrote", out / "paper.webp", out / "paper-bar.webp")


if __name__ == "__main__":
    main()
