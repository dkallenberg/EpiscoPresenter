#!/usr/bin/env python3
"""Draw the layout guides for making a background set with an image
generator (docs/background-guides/). Each guide is a 1920x1080 picture of
one place in a set: magenta where decoration goes, flat colours where the
picture must stay plain (light or dark, as the text on it needs), and
pale pink where the camera picture covers the decoration (or the key
colour, for the lower third). Upload a guide with its prompt from docs/background-prompts.md:
image generators follow a picture of the layout much better than pixel
numbers.

The areas are the built-in designs' (ui/js/backgrounds.js) and match the
prompts.

    python3 tools/backgrounds/guides.py [out_dir]

Needs Pillow.
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw

W, H = 1920, 1080

DECOR = (255, 0, 255)      # decoration goes here
LIGHT = (245, 240, 228)    # plain, light: dark text
DARK = (64, 64, 64)        # plain, dark in the theme's colour: light text
CHARCOAL = (53, 53, 53)    # plain charcoal: light text
HIDDEN = (255, 190, 255)   # under the camera: the decoration's background colour, no detail
LABEL = (176, 130, 60)     # the psalm title box: white text
BLUE_KEY = (0, 0, 255)     # the stream key colour
GREEN = (0, 255, 0)        # cut out afterwards (transparent)

# Where the video switcher puts the camera picture over each stream design,
# measured from the parish's live stream. The bottom bar has two: beside the
# psalm title (x 839-1847) and wide (x 93-1824, the Eucharistic Prayer); the
# guide marks the part both cover, as the rest shows in one or the other.
CAMERA = {
    "stream-prayers": (988, 60, 1854, 1023),
    "stream-hymn": (1108, 33, 1854, 1050),
    "stream-bar-bottom": (839, 34, 1824, 601),
    # A 16:9 picture inside the window (x 208-1712, y 0-842): the frame
    # around the window comes right up to it.
    "stream-welcome": (219, 0, 1698, 836),
}

# name: (background, [((x0, y0, x1, y1), colour), ...]), drawn in order.
GUIDES = {
    "sanctuary-prayers": (DECOR, [((0, 92, W, 988), LIGHT)]),
    "sanctuary-title": (DECOR, [((0, 92, W, 988), DARK)]),
    "sanctuary-psalms": (DECOR, [((0, 92, W, 988), CHARCOAL)]),
    # Hymn words are centred in x 110-1810, y 70-990: decoration only in
    # the margins (corner ornaments may reach in where the lines are short).
    "sanctuary-hymn": (DECOR, [((110, 70, 1810, 990), DARK)]),
    "stream-prayers": (DECOR, [((58, 0, 893, H), DARK), (CAMERA["stream-prayers"], HIDDEN)]),
    "stream-hymn": (DECOR, [((58, 0, 1048, H), LIGHT), (CAMERA["stream-hymn"], HIDDEN)]),
    "stream-bar-bottom": (DECOR, [((0, 656, W, 1024), DARK), ((94, 303, 476, 386), LABEL), (CAMERA["stream-bar-bottom"], HIDDEN)]),
    "stream-lower-third": (BLUE_KEY, [((29, 810, 1354, 1054), DECOR), ((61, 842, 1322, 1022), DARK)]),
    "stream-lower-third-box": (GREEN, [((29, 810, 1354, 1054), DECOR), ((61, 842, 1322, 1022), DARK)]),
    "stream-welcome": (DECOR, [(CAMERA["stream-welcome"], HIDDEN), ((182, 868, 1738, H), DARK)]),
}


def draw(background, areas):
    im = Image.new("RGB", (W, H), background)
    d = ImageDraw.Draw(im)
    for (x0, y0, x1, y1), colour in areas:
        d.rectangle([x0, y0, x1 - 1, y1 - 1], fill=colour)
    return im


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[2] / "docs" / "background-guides")
    out.mkdir(parents=True, exist_ok=True)
    for name, (background, areas) in GUIDES.items():
        draw(background, areas).save(out / f"{name}.png", optimize=True)
        print(out / f"{name}.png")


if __name__ == "__main__":
    main()
