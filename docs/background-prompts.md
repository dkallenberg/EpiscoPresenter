# Background descriptions for an image generator

Prompts for making a background set with an AI image generator such as
Nano Banana. Each picture is described on its own, so it can be pasted on
its own. Fill in **THEME** (the season or occasion) and **PALETTE** (its
colours) the same way in every prompt, so the set matches.

Every picture is **1920 × 1080 pixels (16:9)**. Coordinates are in pixels
from the top-left corner. Text is drawn by the app afterwards in a clean
sans-serif (Calibri), so the pictures must contain **no words, letters,
numbers or symbols that look like text**.

Save each one under its file name (`.png`, `.jpg` or `.webp`) and add them
in **⚙ Settings → Background sets… → Add pictures…**.

## Layout guides (upload one with each prompt)

Generators often ignore pixel numbers: asked for a 92 px band, they draw
one twice as tall, and it runs into the text. They follow a picture of the
layout much better. [`background-guides/`](background-guides/) has a
1920 × 1080 guide for each picture below, named like it:

| Colour in the guide | Means |
| --- | --- |
| Magenta | Decoration goes here, and nowhere else. |
| Cream | Plain and light: dark text is written on it. |
| Dark grey / charcoal | Plain and dark, in the theme's colour: light text. |
| Gold-brown box (bar across the bottom) | The psalm title box: white text. |
| Pale pink | Under the camera picture: the video switcher puts the camera over it, so anything drawn there is hidden. Continue the background colour of the decoration around it, plain, with no motifs or detail. |
| Blue `#0000FF` (lower third) | The key colour: keep it pure and even. |
| Green `#00FF00` (lower-third box) | Cut out afterwards to transparent. |

Upload the guide with the prompt and start the prompt with:

> Using this image as the exact layout: replace only the magenta areas
> with the decoration described below. Pale pink areas are hidden behind
> the live camera: fill them with the decoration's own background colour,
> plain, with no motifs or detail. Keep every other area a smooth, plain
> colour of the brightness shown, with no pattern and no text, and keep
> the exact edges of each area and the 16:9 size.

The guides are drawn by `tools/backgrounds/guides.py` from the built-in
designs' areas and the camera positions measured from the parish's live
stream; run it again if those change.

### Where the camera goes on the stream

The video switcher puts the camera picture over the stream background, so
each stream design leaves room for it (1920 × 1080 pixels):

| Picture | Camera picture |
| --- | --- |
| `stream-prayers` | x 988–1854, y 60–1023, right of the text panel |
| `stream-hymn` | x 1108–1854, y 33–1050, right of the wide text panel |
| `stream-bar-bottom` | x 839–1847, y 34–601 beside the psalm title; x 93–1824, y 34–602 (wide) for the Eucharistic Prayer. The guide marks the part both cover. |
| `stream-welcome` | x 219–1698, y 0–836 (16:9), in the window above the information bar; before the service the switcher shows the sanctuary screen's announcement slides there |
| `stream-lower-third`, `stream-lower-third-box` | the whole screen, through the key colour |

## Shared instructions (paste at the start of every prompt)

> A 1920 × 1080 pixel (16:9) presentation background for an Episcopal
> church service. Theme: THEME. Colours: PALETTE. Elegant, reverent and
> calm; flat, even lighting; no people, no words, no letters, no numbers,
> no logos, no watermark, no frame around the whole image. Any area marked
> for text must be smooth and low in detail, with no pattern or object
> that would fight with the text, and must keep the brightness given so
> the text colour stays easy to read from the back of a church. Decoration
> stays inside the areas marked for it, with crisp, straight edges where
> one area meets another. Any area marked for the camera is covered by the
> live video, so nothing drawn there is ever seen: fill it with the same
> background colour as the decoration around it, plain, with no motifs or
> detail, and put the main motifs (stars, candles, symbols) in the parts
> of the decoration that stay visible around it.

---

## 1. Sanctuary · prayers — `sanctuary-prayers`

> Layout: a decorative band across the top, from y 0 to y 92, and another
> across the bottom, from y 988 to y 1080, both the full width. Between
> them, from y 92 to y 988, one large plain panel the full width.
>
> The panel is **light**: a pale, warm, smooth surface (about 85–95 %
> brightness) with at most a very soft gradient or texture. Dark text will
> be written on it, dark grey **#404040** with bold lines in **black
> #000000**, about 70 px high, filling the area x 70 to 1850, y 135 to 945.
> Keep that area plain and evenly light. The two bands carry the theme's
> decoration.

## 2. Sanctuary · title cards — `sanctuary-title`

> The same layout: decorative bands at y 0–92 and y 988–1080, a full-width
> plain panel from y 92 to y 988.
>
> The panel is **dark to medium-dark** in the theme's main colour (about
> 20–40 % brightness), smooth, with at most a soft gradient. **White text
> (#FFFFFF)** will be written on it: titles up to 128 px high centred in
> the middle of the screen, and readings and headings about 70 px high, in
> the area x 70 to 1850, y 135 to 945. Keep that area plain and evenly
> dark.

## 3. Sanctuary · psalms — `sanctuary-psalms`

> The same layout: decorative bands at y 0–92 and y 988–1080, a full-width
> plain panel from y 92 to y 988.
>
> The panel is **very dark charcoal** (about 15–25 % brightness), nearly
> neutral, smooth. **White text (#FFFFFF)** about 70 px high will fill the
> area x 70 to 1850, y 135 to 945; a picture of sheet music (black notes on
> white) may sit in x 70–1850, y 245–675. Keep that area plain.

## 4. Sanctuary · hymn words — `sanctuary-hymn`

> One full-screen background with no bands or panels. It must be **dark**
> everywhere text goes (no brighter than about 15 %): **bold white text
> (#FFFFFF)** about 76 px high, centred, fills the area x 110 to 1810, y 70
> to 990, and a small white caption (18 px) sits at the bottom-left, x 12
> to 1400, y 1040 to 1074. Decoration, if any, is subtle and kept to the
> edges and corners, outside the text area.

## 5. Live stream · prayers — `stream-prayers`

> Layout, from left to right, each the full height (y 0 to 1080): a narrow
> decorative strip x 0–32; a thin vertical border x 32–58; a plain text
> panel x 58–893; a vertical border x 893–929; and a large decorative area
> x 929–1920 on the right. The camera picture covers x 988–1854, y 60–1023
> of that area: fill it with the same background colour as the decoration
> around it, plain, with no motifs or detail (anything there is hidden).
> Only a frame of the right-hand decoration stays visible around the
> camera, about 60 px wide: x 929–988 and x 1854–1920 down the sides,
> y 0–60 across the top and y 1023–1080 across the bottom. Put the
> decoration's detail in that frame and in the strip x 0–32.
>
> The text panel is **dark** in the theme's main colour (about 20–35 %
> brightness), smooth. On it, text in **cream (#F6EFC4)**, with headings
> and bold lines in **white (#FFFFFF)**: a 60 px bold title at x 74–874,
> y 22–94; a 43 px italic heading at y 94–146; and 52 px text in x 74–874,
> y 150–1058. Keep the panel plain. The borders are a simple solid edge
> in an accent colour.

## 6. Live stream · hymns — `stream-hymn`

> Layout, from left to right, each the full height: a narrow decorative
> strip x 0–58; a plain text panel x 58–1048; and a decorative area
> x 1048–1920 on the right. The camera picture covers x 1108–1854,
> y 33–1050 of that area: fill it with the same background colour as the
> decoration around it, plain, with no motifs or detail (anything there is
> hidden). Only a thin frame of the right-hand decoration stays visible
> around the camera: x 1048–1108 and x 1854–1920 down the sides, y 0–33
> across the top and y 1050–1080 across the bottom. Put the decoration's
> detail in that frame and in the strip x 0–58.
>
> The text panel is **light** (about 85–95 % brightness), warm and smooth.
> On it, **dark text: #2B2B2B**, headings **#111111**, bold lines
> **#000000**: a 60 px bold title at x 74–1034, y 22–94; a 43 px italic
> hymn title at y 94–146; bold 52 px verses in x 74–1034, y 150–980; and
> 22 px credits at y 990–1070. Keep the panel plain.

## 7. Live stream · bar across the bottom — `stream-bar-bottom`

> Layout, top to bottom, each the full width: a large decorative area
> y 0–633; a thin horizontal border y 633–656; a plain bar y 656–1024; a
> thin border y 1024–1047; a decorative strip y 1047–1080.
>
> The bar is **dark** in the theme's main colour (about 20–35 %
> brightness), smooth. **Cream text (#F6EFC4)**, with bold lines in white,
> about 50 px high, fills x 56 to 1864, y 672 to 1016.
>
> In the decorative area, a small solid label box in an accent colour
> (gold, for example) at x 94–476, y 303–386, with a thin outline: a short
> **bold white (#FFFFFF) 50 px** title is centred in it, so it must be
> dark or saturated enough for white text. Below it, x 90–790, y 398–624,
> a picture of sheet music (black on white) may be placed; keep that spot
> quiet.
>
> The camera picture covers x 839–1847, y 34–601 at the right of the
> decorative area: fill it with the same background colour as the
> decoration around it, plain, with no motifs or detail (anything there is
> hidden). For the Eucharistic Prayer the camera is wider, x 93–1824,
> y 34–602, and covers the label box and most of the decorative area, so
> the decoration around both shapes must look finished. What stays visible
> in both: a frame about 35–90 px wide, x 0–93 down the left, x 1847–1920
> down the right, y 0–34 across the top and y 602–633 above the bar, plus
> the borders and the bottom strip. Put the main motifs there; the area
> x 93–839 around the label box shows only beside the psalm title.

## 8. Live stream · lower third — `stream-lower-third`

> The whole image is a single flat, perfectly even **pure blue #0000FF**
> (the video switcher's key colour, which is replaced by the camera) except
> for one framed box at the bottom-left. Only the box is seen on the stream:
> all the decoration belongs in its frame.
>
> The box's frame runs from x 29 to 1354 and y 810 to 1054, a border about
> 32 px thick in an accent colour. Inside it, the panel x 61 to 1322,
> y 842 to 1022 is **dark** in the theme's main colour (about 20–35 %
> brightness), smooth. **White text (#FFFFFF)** goes in x 78 to 1306,
> y 846 to 1014: a 32 px bold title line on top and 50 px text centred
> below it.
>
> No shadow, glow or gradient outside the box: anything other than pure
> #0000FF outside it will show on the live stream.

## 9. Live stream · lower-third box — `stream-lower-third-box`

> Exactly the same box as picture 8 (frame x 29–1354, y 810–1054; panel
> x 61–1322, y 842–1022; the same colours), with everything outside the box
> transparent, saved as a PNG.

Image generators usually cannot make transparent backgrounds. Ask for the
box on a flat pure-green (#00FF00) background instead, then remove the
green in an image editor, or skip this picture: the app uses picture 8
with a blue key.

## 10. Live stream · welcome window — `stream-welcome`

> Layout: decorative strips down the left (x 0–182) and right (x 1738–1920)
> edges, the full height. Between them, at the top, a large window
> x 219–1698, y 0–836 (16:9), with a decorative frame around it that comes
> right up to its edges (x 182–219 on the left, x 1698–1738 on the right,
> y 836–868 below). Below that, an information bar x 182–1738, y 868–1080.
>
> The window is filled with the same background colour as the decoration
> around it, plain, with no motifs or detail: the video switcher puts the
> camera, or the announcement slides, exactly over it, so nothing drawn
> there is seen and no dark gap shows around it. The visible decoration is
> the two side strips and the frame; put the main motifs in the side
> strips. The information bar is **dark** in the theme's main colour
> (about 20–35 % brightness), smooth: **white text (#FFFFFF)** is centred
> in x 200 to 1720, y 880 to 1066: three lines about 30 px high before the
> service, or one bold title about 70 px high.

---

## Checking a picture

The generator may not place things to the exact pixel. Before using a
picture, open a test service, choose the set for it (**Service settings →
Background set**), and step through a prayer, a reading, a psalm, a hymn
and the welcome on both screens. The text must sit inside its panel, and
the stream's key colour must key out cleanly.
