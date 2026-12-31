# Backgrounds and layouts

Every cue has a **look** on each output (the sanctuary screen and the live
stream). A look has four settings:

| Setting | Values |
| --- | --- |
| Background | an image file, a built-in design, a solid colour (`#000000`), `key` (the stream key colour), `builtin:overlay` (the stream's text panel alone over the camera; see [Overlay](#overlay-the-text-panel-over-the-camera)), or `camera` (the live camera on the sanctuary, in place of the slide; the stream shows the key colour) |
| Layout | where the text goes; see the table below |
| Text | `dark` (dark text for light backgrounds) or `light` (cream and white text for dark ones) |
| Fit | `fill` (crop to cover), `fit` (letterbox), `stretch` |

## Where looks come from

Each layer overrides only the settings it names, in this order:

1. **Built-in default for the item type.** For example, a collect gets light glass on the sanctuary and the dark left panel on the stream.
2. **Service default for the type** (`[looks.collect.stream]` in the plan). The editor's **Use for all … items** button sets this.
3. **The `.ewm` file's `default_background:`** (sanctuary only).
4. **The cue's own look** (`[cue.sanctuary]` / `[cue.stream]` in the plan). The editor's **Backgrounds & layout** panel sets this.

If a layer changes the **layout** without naming a background or text tone,
the background and tone switch to the new layout's defaults. A lower third
never inherits the glass-bar artwork.

```toml
stream_key = "#0000ff"            # optional; blue by default

[looks.collect.stream]
background = "backgrounds/Stream Prayer.png"

[[cue]]
file = "liturgies/dismissal.ewm"
[cue.stream]
layout = "lower_third"
```

Image paths are relative to the service plan's folder. Put the parish's
images in `backgrounds/` beside the plan, or use **Import to library…** in the
background picker. Images in the app's own library are stored with absolute
paths.

## Built-in defaults

| Item type | Sanctuary | Stream |
| --- | --- | --- |
| Prayer, collect, acclamation, other | Glass · light, centered, dark text | Stream panel · colour, left panel |
| Eucharistic Prayer | Glass · light, centered | Stream bottom bar |
| Hymn | Black, lyrics | Stream panel · light, left panel (wide), dark text |
| Psalm | Glass · charcoal, centered, light text | Stream bottom bar |
| Gospel | Glass · colour, centered, light text | Stream bottom bar |
| Reading, sermon, anthem, announcements | Glass · colour, centered, light text | Key colour, lower third |
| Reading with its text shown (`slide_text: true`) | Title and responses as above; the scripture slides on Old paper (`builtin:paper`), dark text | The title in the usual lower third; the rest on old paper across the lower third (`builtin:paper-bar`, over the key colour), bottom bar, dark text |
| …on heavy paper (`slide_paper: heavy`) | The same, on `builtin:heavy-paper` | The same, on `builtin:heavy-paper-bar` |
| Gospel with its text shown | As a reading's: title and responses as above, the scripture slides on Old paper (or heavy, as a reading's) | The music and the announcement in the bottom bar as above; the scripture slides on the paper bar |

Before the first cue, the stream shows the **Welcome window** design. Its
info bar has three lines: the service, date and time ("The Holy Eucharist
on the Twenty-Fourth Sunday after Pentecost, November 8, 2026, 10:30
a.m."; an event or a service with its own title goes by that title), the
welcome with the parish's name from Parish details ("Welcome to the
Cathedral of St. James"), and the prelude from Service settings
("Prelude: *Adagio,* Johann Sebastian Bach, arr. by Homer Whitfield"). Any cue can use it with the `info_bar`
layout, for example for the postlude.

Every built-in design (sanctuary glass light / colour / charcoal, stream
panels, bottom bar, lower third and welcome window) is the parish's own
artwork in these seasons, bundled with the app in `ui/backgrounds/`:

| Colour (and season) | Artwork | Notes |
| --- | --- | --- |
| Green | `green/` | |
| White (Christmas, Easter, feasts) | `white/` | The lower-third box is light, so its words are drawn dark. |
| Blue, or Violet in Advent | `advent/` | Its *Title* glass also serves for the psalms (charcoal). |
| Violet (Lent) | `lent/` | Its dark glass serves for title cards and psalms; the psalm bar's gold title box is the Advent set's. |
| Red in Holy Week (Palm Sunday, Maundy Thursday) | `blood-red/` | Has its own hymn background; its dark glass serves for psalms; the psalm bar's title box is the Advent set's. |
| Black (Good Friday, Holy Saturday) | `black/` | Has its own hymn background; no welcome window (the drawn one is used); the psalm bar's title box is the Advent set's, in grey. |
| Red on other days (Pentecost, martyrs, ordinations) | `bright-red/` | Its lower-third box was on a blue key; the psalm bar's title box is the Advent set's. |

The season decides which purple set a violet item uses (Advent's in
Advent, Lent's otherwise) and which red (Blood Red in Holy Week, Bright Red
otherwise). Every colour now has the parish's artwork; a design a set lacks
is drawn in the liturgical colour with the same geometry.

Hymn words on the sanctuary screen (`builtin:lyrics`) are on black, or on
the season's own hymn background where its set has one (Blood Red, Black). To add a set to the app itself, put images named like those in
`green/` (1920×1080; the names are in `FILE_NAMES` in `ui/js/backgrounds.js`)
into a new folder under `ui/backgrounds/` and add it to `ARTWORK` and
`artworkSet` there.

## The parish's own background sets

A parish adds its own sets without a new version of the app: **⚙ Settings →
Background sets…** (`ui/js/control/bgsets.js`, `src-tauri/src/bgsets.rs`).
Each set is a folder in the parish library, kept in step between computers
with the rest of `backgrounds/`:

```text
backgrounds/sets/christmas/
  set.json            {"name": "Christmas", "colors": ["White"], "seasons": ["Christmas"], "dark_text": true}
  sanctuary-prayers.jpg   stream-prayers.png   stream-lower-third-box.png …
```

* The pictures are named by their place, as in the built-in sets
  (`.png`, `.jpg`, `.webp` or `.gif`):

  | File name | Place | Built-in background (in looks and plans) |
  | --- | --- | --- |
  | `sanctuary-prayers` | Sanctuary · prayers | `builtin:glass-light` |
  | `sanctuary-title` | Sanctuary · title cards | `builtin:glass-dark` |
  | `sanctuary-psalms` | Sanctuary · psalms | `builtin:glass-charcoal` |
  | `sanctuary-hymn` | Sanctuary · hymn words | `builtin:lyrics` |
  | `stream-prayers` | Live stream · prayers | `builtin:panel-dark` |
  | `stream-hymn` | Live stream · hymns | `builtin:panel-light` |
  | `stream-bar-bottom` | Live stream · bar across the bottom | `builtin:bar-bottom` |
  | `stream-lower-third` | Live stream · lower third | `key` with the box |
  | `stream-lower-third-box` | Live stream · lower-third box | (drawn over the key colour) |
  | `stream-welcome` | Live stream · welcome window | `builtin:window` |

  **Add pictures…** takes several at once and puts each where its file name
  says ("Christmas sanctuary prayers.jpg" is Sanctuary · prayers). Sets made
  before these names (`glass-light.jpg`, `panel-dark.png` …) are still read;
  a picture added to such a set is saved under the new name.
* `colors` and `seasons` say when the set is used (none: any). For a
  service's colour and season, the set naming both comes first, then one
  naming either; a set naming neither is used only when chosen.
* A service can choose a set for itself: **Service settings → Slides and screens → Background
  set** (`background_set` in the plan, the set's folder name).
* A place a parish set has no picture for uses the built-in set's picture
  for the colour and season (or the drawn design); without
  `sanctuary-psalms`, its `sanctuary-title` stands in.
* `dark_text`: the set's lower-third box is light, so its words are drawn
  dark.

The old paper (`ui/backgrounds/paper/`, drawn by `tools/backgrounds/paper.py`)
and the heavy paper (new cream stock, drawn by `tools/backgrounds/heavy_paper.py`)
are the same in every colour and season. `paper-bar` and `heavy-paper-bar` are
transparent above the paper (y 58.6 % down), so the stream's key colour, and the camera, show there.

## Text areas (for making your own backgrounds)

Positions are percentages of a 16:9 canvas, so they hold for 1920×1080 or 1280×720.
For an image generator, use the prompts in [background-prompts.md](background-prompts.md)
with the layout guides in [background-guides/](background-guides/). Where the
video switcher puts the camera on each stream design is listed there too
([Where the camera goes on the stream](background-prompts.md#where-the-camera-goes-on-the-stream)).

| Layout | Text area | Notes |
| --- | --- | --- |
| `centered` | x 3.6–96.4 %, y 12.5–87.5 % | glass bands end at 8.5 % and start at 91.5 % |
| `lyrics` | x 5.7–94.3 %, y 6.5–91.7 % | centered, bold; caption at the bottom-left |
| `left_panel` | x 3.9–45.5 %, y 2–98 % | inside the panel at x 3.2–46.8 % (border columns at 1.7–3.0 % and 47.0–48.3 %) |
| `left_panel_wide` | x 3.9–53.9 %, y 2–92.6 % | inside the panel at x 3.0–54.5 %; hymn credits at the bottom-left |
| `bottom_bar` | x 2.9–97.1 %, y 62.2–94.1 % | the bar is y 60.7–94.8 % between brick rows; label tag at x 4.9–24.8 %, y 28.1–35.7 % |
| `info_bar` | x 10.4–89.6 %, y 81.5–98.7 % | the bar under the welcome window, x 9.5–90.5 %, y 80.8–99.7 %; the window above is for the camera |
| `lower_third` | x 4.1–68 %, y 78.3–93.9 % | inside a framed bar at x 1.5–70.4 %, y 74.8–97.5 % (panel x 3.3–68.5 %, y 78–94.1 %); the rest is key colour |

For `lower_third` with the **built-in** background, the app paints the key
colour with the frame. With the default blue key it uses the parish artwork,
whose blue is a slight gradient (about `#1D1CE5` to `#3736FC`); with any other
key colour it draws the frame on a solid fill. With your **own** image, include both the key colour and
the frame in the image.

## Overlay: the text panel over the camera

`builtin:overlay` (in the background picker: **Overlay: the text panel over
the camera**) is for the live stream. It draws only the layout's text panel,
in the liturgical colour with a black border, and fills the rest of the
screen with the key colour, so the video switcher shows the camera full
screen around the words. The panel's shade follows the look's **Text**:
with light text it is a darker shade of the colour than the designs'
panels, so the cream text stays easy to read over any picture; with dark
text (the hymns' overlay) it is the colour's light tint, as the hymn panel
is.

The panel follows the layout, in the same place as the text:

| Layout | Panel |
| --- | --- |
| `left_panel` | the left edge to x 893, the full height |
| `left_panel_wide` | the left edge to x 1048, the full height (hymns) |
| `bottom_bar` | y 656–1024, the full width |
| `info_bar` | x 182–1738, y 868 to the bottom |
| `lower_third` | the lower-third box, x 61–1322, y 842–1022 |
| `centered` | the whole screen but a 58 px margin |

The border is drawn only where the panel meets the camera. The usual looks
include three overlays: **Overlay: text on the left over the camera**,
**Overlay: wide text on the left over the camera (hymns)**, with dark text
on a light panel, and **Overlay:
bar across the bottom over the camera**. The overlay is drawn by the app in
each colour, not taken from a background set, and the panels keep these
places if a slide type's text is moved in the Layout tool.

## Keying the stream

The lower-third box is the parish artwork: the season's panel with the gold
border (`stream-lower-third-box.webp` in each set, cut out of the artwork onto a
transparent layer; the green set's for Red and Black). It is drawn over the
flat key colour with any key colour, so the switcher keys everything but
the box.

Lower thirds are keyed by the video switcher on the stream key colour
(`#0000FF` by default). Change it in **⚙ Settings → Service settings → Slides and screens** (Blue, Green, Transparent
or a custom colour). **Blackout** on the stream output fills it with the key
colour, so only the camera shows.
