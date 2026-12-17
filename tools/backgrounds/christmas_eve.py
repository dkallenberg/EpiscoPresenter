#!/usr/bin/env python3
"""Draw the "Christmas Eve" background set: midnight-blue and gold stained
glass with the Star of Bethlehem, on the same geometry as the built-in sets
(ui/js/backgrounds.js, docs/backgrounds.md), so every layout's text lands
where it does on the parish artwork.

    python3 tools/backgrounds/christmas_eve.py [out_dir]

Writes set.json and one picture per place, by its file name (sanctuary-prayers.webp …) into
out_dir (default: examples/background-sets/christmas-eve). Copy that folder
into the parish library's backgrounds/sets/, or use ⚙ Settings →
Background sets… → Add pictures… Needs Pillow.
"""

import json
import math
import random
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

S = 2  # drawn at twice the size, then reduced, for smooth edges
W, H = 1920, 1080

LEAD = (22, 20, 26)
BRICK = (176, 128, 46)  # gold bricks in place of the brown
GOLD = (214, 166, 58)
TAG = (166, 112, 32)

# Glass panes: mostly night blues, candle golds, a little ivory, holly green
# and crimson. (colour, weight)
PANES = [
    ((16, 30, 72), 10), ((24, 44, 100), 10), ((34, 60, 128), 8), ((12, 22, 54), 7),
    ((46, 78, 150), 5), ((40, 34, 96), 4),  # indigo
    ((216, 168, 60), 4), ((232, 196, 98), 3), ((190, 132, 40), 2),
    ((244, 234, 206), 1.5),
    ((30, 82, 58), 1.6), ((132, 30, 44), 1.4),
]
STAR_GOLD = [(246, 214, 120), (236, 190, 76), (222, 168, 56), (250, 232, 170)]


def s(v):
    return int(round(v * S))


def pick(rand):
    total = sum(w for _, w in PANES)
    x = rand.random() * total
    for c, w in PANES:
        x -= w
        if x <= 0:
            return c
    return PANES[0][0]


def shade(c, t):
    """Lighten (t>0) or darken (t<0) a colour."""
    if t >= 0:
        return tuple(int(v + (255 - v) * t) for v in c)
    return tuple(int(v * (1 + t)) for v in c)


def glass(img, rand, x, y, w, h, cell=150):
    """Leaded glass filling a rectangle: recursive guillotine cuts, each
    pane with a soft diagonal sheen."""
    d = ImageDraw.Draw(img)
    panes = []

    def split(x, y, w, h, depth):
        big = w > cell * 1.4 or h > cell * 1.1
        if (big or (depth < 2 and rand.random() < 0.5)) and w > 40 and h > 30:
            if w / h > 1.3 or (w / h > 0.7 and rand.random() < 0.5):
                cut = round(w * (0.3 + rand.random() * 0.4))
                split(x, y, cut, h, depth + 1)
                split(x + cut, y, w - cut, h, depth + 1)
            else:
                cut = round(h * (0.3 + rand.random() * 0.4))
                split(x, y, w, cut, depth + 1)
                split(x, y + cut, w, h - cut, depth + 1)
            return
        panes.append((x, y, w, h))

    split(x, y, w, h, 0)
    for (px, py, pw, ph) in panes:
        c = pick(rand)
        # A two-stop sheen: a little lighter at the top-left.
        top, bot = shade(c, 0.10), shade(c, -0.12)
        for i in range(s(ph)):
            t = i / max(1, s(ph) - 1)
            col = tuple(int(a + (b - a) * t) for a, b in zip(top, bot))
            d.line([(s(px), s(py) + i), (s(px + pw), s(py) + i)], fill=col)
        d.rectangle([s(px), s(py), s(px + pw), s(py + ph)], outline=LEAD, width=s(4))
        # A small star in some of the larger dark panes.
        if pw > 60 and ph > 60 and sum(c) < 260 and rand.random() < 0.18:
            r = min(pw, ph) * (0.18 + rand.random() * 0.1)
            star(img, px + pw / 2, py + ph / 2, r, r * 0.38, 4, rand.choice(STAR_GOLD), lead=3)


def star_points(cx, cy, r_out, r_in, n, rot=-math.pi / 2, long_ray=None):
    pts = []
    for i in range(2 * n):
        a = rot + i * math.pi / n
        r = r_out if i % 2 == 0 else r_in
        if long_ray and i % 2 == 0 and abs(math.sin(a) - 1) < 1e-6:
            r = long_ray  # the ray pointing down, toward the manger
        pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    return pts


def star(img, cx, cy, r_out, r_in, n, color, lead=4, long_ray=None, facets=False):
    d = ImageDraw.Draw(img)
    pts = star_points(cx, cy, r_out, r_in, n, long_ray=long_ray)
    if facets:
        # Each ray two panes, light and shade, as cut glass.
        for i in range(0, 2 * n, 2):
            tip = pts[i]
            left, right = pts[i - 1], pts[(i + 1) % (2 * n)]
            d.polygon([(s(cx), s(cy)), (s(left[0]), s(left[1])), (s(tip[0]), s(tip[1]))], fill=shade(color, 0.25))
            d.polygon([(s(cx), s(cy)), (s(tip[0]), s(tip[1])), (s(right[0]), s(right[1]))], fill=shade(color, -0.08))
            d.line([(s(cx), s(cy)), (s(tip[0]), s(tip[1]))], fill=LEAD, width=s(lead * 0.75))
    else:
        d.polygon([(s(x), s(y)) for x, y in pts], fill=color)
    d.line([(s(x), s(y)) for x, y in pts + [pts[0]]], fill=LEAD, width=s(lead), joint="curve")


def great_star(img, cx, cy, r):
    """The Star of Bethlehem: a soft glow, an eight-pointed faceted star
    with a long lower ray, and a white heart."""
    glow = Image.new("RGBA", img.size, (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    for k in range(12, 0, -1):
        rr = r * (0.6 + k * 0.16)
        gd.ellipse([s(cx - rr), s(cy - rr), s(cx + rr), s(cy + rr)], fill=(255, 222, 140, 24))
    glow = glow.filter(ImageFilter.GaussianBlur(s(r * 0.25)))
    img.alpha_composite(glow)
    # Back star (rotated), then the front star.
    d_pts = star_points(cx, cy, r * 0.78, r * 0.3, 4, rot=-math.pi / 2 + math.pi / 4)
    ImageDraw.Draw(img).polygon([(s(x), s(y)) for x, y in d_pts], fill=(232, 186, 80))
    ImageDraw.Draw(img).line([(s(x), s(y)) for x, y in d_pts + [d_pts[0]]], fill=LEAD, width=s(4))
    star(img, cx, cy, r, r * 0.26, 4, (244, 206, 104), lead=5, long_ray=r * 1.9, facets=True)
    rr = r * 0.16
    ImageDraw.Draw(img).ellipse([s(cx - rr), s(cy - rr), s(cx + rr), s(cy + rr)], fill=(255, 248, 226), outline=LEAD, width=s(4))


def night_star(img, cx, cy, r):
    """A star shining in the sky: a soft glow and slender light rays."""
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    for k in range(8, 0, -1):
        rr = r * k * 0.22
        d.ellipse([s(cx - rr), s(cy - rr), s(cx + rr), s(cy + rr)], fill=(255, 226, 150, 18))
    layer = layer.filter(ImageFilter.GaussianBlur(s(r * 0.3)))
    d = ImageDraw.Draw(layer)
    for pts in (star_points(cx, cy, r, r * 0.1, 4, long_ray=r * 1.6),
                star_points(cx, cy, r * 0.5, r * 0.08, 4, rot=-math.pi / 4)):
        d.polygon([(s(x), s(y)) for x, y in pts], fill=(255, 238, 190, 235))
    rr = r * 0.12
    d.ellipse([s(cx - rr), s(cy - rr), s(cx + rr), s(cy + rr)], fill=(255, 255, 245, 255))
    img.alpha_composite(layer)


def bricks(img, x, y, w, h, vertical=False, length=120):
    d = ImageDraw.Draw(img)
    d.rectangle([s(x), s(y), s(x + w), s(y + h)], fill=BRICK, outline=LEAD, width=s(3))
    # A faint highlight along one edge, as gilt.
    if vertical:
        d.line([(s(x + 3), s(y)), (s(x + 3), s(y + h))], fill=shade(BRICK, 0.3), width=s(2))
        yy = y + length
        while yy < y + h:
            d.line([(s(x), s(yy)), (s(x + w), s(yy))], fill=LEAD, width=s(3))
            yy += length
    else:
        d.line([(s(x), s(y + 3)), (s(x + w), s(y + 3))], fill=shade(BRICK, 0.3), width=s(2))
        xx = x + length
        while xx < x + w:
            d.line([(s(xx), s(y)), (s(xx), s(y + h))], fill=LEAD, width=s(3))
            xx += length


def gradient(w, h, c0, c1, radial=False, center=(0.5, 0.45)):
    """A smooth fill, made small and enlarged (cheap and banding-free enough)."""
    sw, sh = max(2, w // 8), max(2, h // 8)
    g = Image.new("RGB", (sw, sh))
    px = g.load()
    for j in range(sh):
        for i in range(sw):
            if radial:
                dx, dy = i / sw - center[0], (j / sh - center[1]) * h / w
                t = min(1.0, math.hypot(dx, dy) / 0.62)
            else:
                t = (i / sw + j / sh) / 2
            px[i, j] = tuple(int(a + (b - a) * t) for a, b in zip(c0, c1))
    return g.resize((w, h), Image.BICUBIC).convert("RGBA")


def panel(img, x, y, w, h, c0, c1, radial=False, stars=0, rand=None):
    g = gradient(s(w), s(h), c0, c1, radial)
    if stars and rand:
        sky(g, rand, stars, faint=True)
    img.alpha_composite(g, (s(x), s(y)))
    ImageDraw.Draw(img).rectangle([s(x), s(y), s(x + w), s(y + h)], outline=LEAD, width=s(4))


def sky(img, rand, n, faint=False, avoid=None):
    """Scattered stars: pin-points, a few with a soft glow."""
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    w, h = img.size
    for _ in range(n):
        x, y = rand.random() * w, rand.random() * h
        r = (0.6 + rand.random() ** 3 * 2.2) * S
        a = int((40 if faint else 120) + rand.random() * (50 if faint else 135))
        d.ellipse([x - r, y - r, x + r, y + r], fill=(255, 246, 220, a))
    img.alpha_composite(layer.filter(ImageFilter.GaussianBlur(0.6 * S)))
    img.alpha_composite(layer)


def canvas(fill=(0, 0, 0, 255)):
    return Image.new("RGBA", (s(W), s(H)), fill)


def finish(img, path, alpha=False):
    out = img.resize((W, H), Image.LANCZOS)
    if not alpha:
        out = out.convert("RGB")
    out.save(path, "WEBP", quality=92, method=6)


# Centres (as the built-in sets): candlelit ivory, midnight, night charcoal.
LIGHT = ((252, 246, 228), (234, 220, 184))
NIGHT = ((30, 54, 112), (12, 24, 58))
CHARCOAL = ((36, 38, 48), (16, 17, 24))
PANEL = ((26, 48, 104), (14, 26, 64))  # the stream's dark panels and bars
CREAM = ((250, 244, 226), (236, 224, 192))


def glass_bands(img, rand):
    glass(img, rand, 0, 0, W, 92, 170)
    glass(img, rand, 0, 988, W, 92, 170)
    # A gold star in the middle of each band.
    for cy in (46, 1034):
        star(img, W / 2, cy, 40, 15, 4, (244, 206, 104), lead=4, facets=True)


def design(name, rand):
    img = canvas()
    if name == "glass-light":
        glass_bands(img, rand)
        panel(img, 0, 92, W, 896, *LIGHT, radial=True)
    elif name == "glass-dark":
        glass_bands(img, rand)
        panel(img, 0, 92, W, 896, *NIGHT, radial=True, stars=260, rand=rand)
    elif name == "glass-charcoal":
        glass_bands(img, rand)
        panel(img, 0, 92, W, 896, *CHARCOAL, radial=True)
    elif name == "lyrics":
        # Night sky over the hills of Bethlehem; the star low in a corner
        # outside the verses (x 5.7–94.3 %, y 6.5–91.7 %).
        img.alpha_composite(gradient(s(W), s(H), (10, 16, 38), (2, 4, 12), radial=True, center=(0.5, 1.1)))
        sky(img, rand, 420, faint=True)
        hills = Image.new("RGBA", img.size, (0, 0, 0, 0))
        d = ImageDraw.Draw(hills)
        pts = [(0, H)]
        for i in range(0, W + 40, 40):
            pts.append((i, 1000 + 14 * math.sin(i / 230) + 8 * math.sin(i / 71)))
        pts.append((W, H))
        d.polygon([(s(x), s(y)) for x, y in pts], fill=(4, 6, 14, 255))
        # A few small houses on the ridge, right of the caption.
        for hx in (1500, 1560, 1640, 1700, 1760):
            hh = 22 + (hx * 7 % 17)
            base = 1004 + 14 * math.sin(hx / 230) + 8 * math.sin(hx / 71)
            d.rectangle([s(hx), s(base - hh), s(hx + 44), s(base + 4)], fill=(4, 6, 14, 255))
            if hx % 3 == 0:
                d.rectangle([s(hx + 16), s(base - hh + 8), s(hx + 26), s(base - hh + 18)], fill=(236, 180, 80, 255))
        img.alpha_composite(hills)
        night_star(img, 1858, 44, 30)
    elif name == "panel-dark":
        glass(img, rand, 0, 0, 34, H, 90)
        bricks(img, 32, 0, 26, H, True)
        panel(img, 58, 0, 835, H, *PANEL)
        bricks(img, 893, 0, 36, H, True)
        glass(img, rand, 929, 0, W - 929, H, 160)
        great_star(img, 1424, 330, 140)
    elif name == "panel-light":
        glass(img, rand, 0, 0, 58, H, 90)
        panel(img, 58, 0, 990, H, *CREAM)
        bricks(img, 1048, 0, 26, H, True)
        glass(img, rand, 1074, 0, W - 1074, H, 160)
        great_star(img, 1497, 330, 130)
    elif name == "bar-bottom":
        glass(img, rand, 0, 0, W, 633, 170)
        great_star(img, 1560, 240, 125)
        bricks(img, 0, 633, W, 23)
        panel(img, 0, 656, W, 368, *PANEL)
        bricks(img, 0, 1024, W, 23)
        glass(img, rand, 0, 1047, W, 33, 170)
        # The psalm title's box (white words).
        d = ImageDraw.Draw(img)
        d.rectangle([s(94), s(303), s(94 + 382), s(303 + 83)], fill=TAG, outline=LEAD, width=s(4))
        d.rectangle([s(100), s(309), s(94 + 376), s(303 + 77)], outline=shade(TAG, 0.35), width=s(2))
    elif name == "window":
        glass(img, rand, 0, 0, 182, H, 90)
        glass(img, rand, 1738, 0, W - 1738, H, 90)
        bricks(img, 182, 0, 26, 842, True)
        bricks(img, 1712, 0, 26, 842, True)
        panel(img, 208, 0, 1504, 842, (16, 20, 36), (8, 10, 20))
        bricks(img, 182, 842, 1556, 26)
        panel(img, 182, 868, 1556, 212, *PANEL)
        for cx in (91, 1829):
            star(img, cx, 920, 46, 17, 4, (244, 206, 104), lead=4, facets=True)
    elif name in ("lower-third", "lower-third-frame"):
        if name == "lower-third":
            # The parish's blue key, a slight gradient as in its artwork.
            img.alpha_composite(gradient(s(W), s(H), (29, 28, 229), (55, 54, 252)))
        else:
            img = canvas((0, 0, 0, 0))
        x, y, w, h = 29, 810, 1325, 244
        bricks(img, x, y, w, 32)
        bricks(img, x, y + h - 32, w, 32)
        bricks(img, x, y + 32, 32, h - 64, True)
        bricks(img, x + w - 32, y + 32, 32, h - 64, True)
        panel(img, x + 32, y + 32, w - 64, h - 64, *PANEL)
        for cx in (x + 16, x + w - 16):
            star(img, cx, y + 16, 22, 8, 4, (244, 206, 104), lead=3)
    return img


# Each place's file name (src-tauri/src/bgsets.rs FILE_NAMES).
FILE_NAMES = {
    "glass-light": "sanctuary-prayers", "glass-dark": "sanctuary-title",
    "glass-charcoal": "sanctuary-psalms", "lyrics": "sanctuary-hymn",
    "panel-dark": "stream-prayers", "panel-light": "stream-hymn",
    "bar-bottom": "stream-bar-bottom", "lower-third": "stream-lower-third",
    "lower-third-frame": "stream-lower-third-box", "window": "stream-welcome",
}

PLACES = ["glass-light", "glass-dark", "glass-charcoal", "lyrics", "panel-dark",
          "panel-light", "bar-bottom", "lower-third", "lower-third-frame", "window"]


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "examples/background-sets/christmas-eve")
    out.mkdir(parents=True, exist_ok=True)
    for name in PLACES:
        img = design(name, random.Random(f"christmas-eve|{name}"))
        path = out / f"{FILE_NAMES[name]}.webp"
        finish(img, path, alpha=(name == "lower-third-frame"))
        print("wrote", path)
    # No colours or seasons: used only by a service that chooses it.
    (out / "set.json").write_text(json.dumps({"name": "Christmas Eve", "colors": [], "seasons": []}, indent=2) + "\n")


if __name__ == "__main__":
    main()
