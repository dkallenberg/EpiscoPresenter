# Slide layouts and backgrounds

## An item's look

In the Editor, **Appearance** has a card for each screen with a preview and
one **Look**:

| Sanctuary | Live stream |
| --- | --- |
| As usual for the item's type | As usual for the item's type |
| Stained glass: light, colour or charcoal | Text on the left, camera on the right |
| Black, as for hymn lyrics | Wide text on the left (hymns) |
| Live camera: what the stream shows (no slide) | Bar across the bottom |
| Blank: a black screen | Lower third over the camera |
| | Overlay: text on the left, wide text on the left, or a bar across the bottom, over the camera |
| | Full screen, like the sanctuary |
| | Camera only: nothing shown |

**More…** in each card has the details: the **Background** (built-in
designs in the season's colour, black, the stream's key colour, the
[live camera](Live-Camera) on the sanctuary, or a picture from the media
library), the **Layout**, light or dark **Text**,
and how the picture **Fits**.

The **Overlay** looks show only the text panel, in the season's colour with
a black border; the rest of the stream is the key colour, so the video
switcher shows the camera full screen around the words. The panel sits where
the text goes in its layout. For hymns it is light, with dark text, as the
usual hymn panel is; for the others it is a darker shade of the colour, with
light text, so the words stay easy to read over the picture.

* **Use for all … items** makes this look the default for every item of the
  same kind in the service (for example every Collect), so you set it once.
* **Reset** goes back to the usual look. A **changed** badge marks an item
  with its own look.

The built-in stained-glass designs are the parish's own artwork and change
with the day:

| Colour | Artwork |
| --- | --- |
| Green | the green set |
| White (Christmas, Easter, feasts) | the white and gold set |
| Blue, or Violet in Advent | the Advent set (purple and blue) |
| Violet in Lent | the Lent set (muted purple) |
| Red in Holy Week (Palm Sunday, Maundy Thursday) | the Blood Red set |
| Black (Good Friday, Holy Saturday) | the Black set |
| Red on other days (Pentecost, martyrs) | the Bright Red set |

The colour comes from the service (**⚙ Settings → Service settings**), or an
item's own colour in the Editor (**More… → Colour**).

## Background sets

The parish can add its own sets of background pictures, for a season (a
Christmas set), a colour, or a special day (a patronal festival).

1. **⚙ Settings → Background sets… → ＋ New set**, and give it a name.
2. Tick the **Colours** and **Seasons** it is for. A set ticked *White* and
   *Christmas* is used for white at Christmas; one ticked only *White* for
   every white day. The set naming both is used before one naming only one.
   A set with nothing ticked is used only by the services that choose it.
3. Add its **Pictures**, each 1920 × 1080, one for each place:

   | Place | File name | Used for |
   | --- | --- | --- |
   | Sanctuary · prayers | `sanctuary-prayers` | light middle panel behind dark text |
   | Sanctuary · title cards | `sanctuary-title` | darker middle panel behind light text |
   | Sanctuary · psalms | `sanctuary-psalms` | dark charcoal middle panel behind light text |
   | Sanctuary · hymn words | `sanctuary-hymn` | (optional: black otherwise) |
   | Live stream · prayers | `stream-prayers` | text at the left, camera at the right |
   | Live stream · hymns | `stream-hymn` | the wide text panel light in color |
   | Live stream · bar across the bottom | `stream-bar-bottom` | psalms, Eucharistic Prayer, Gospel |
   | Live stream · lower third | `stream-lower-third` | readings, sermon, announcements |
   | Live stream · lower-third box | `stream-lower-third-box` | the box alone, on a transparent background (PNG) |
   | Live stream · welcome window | `stream-welcome` | before and after the service |

   **Choose…** on a place adds its picture. **Add pictures…** adds several
   at once if their file names say their place (`sanctuary-prayers.png`,
   `Christmas stream prayers.jpg` …). A place without a picture uses the
   built-in artwork. Sets made with the older names (`glass-light.png` …)
   still work.
4. If the lower-third box is light, tick **The lower-third box is light**
   so its words are drawn dark.

Sets are kept in the parish library folder, so every computer has them.

**One service only:** in **⚙ Settings → Service settings → Slides and screens**, choose the set
under **Background set**. *Automatic* goes back to choosing by colour and
season.

## Slide layouts

**⚙ Settings → Slide layouts…** sets, for each kind of slide, where every
piece goes and how its text looks. Changes apply to every service and are
shared through the parish library folder.

1. Pick a slide type on the left (Prayer, Title, Sermon, Hymn, Psalm on the
   sanctuary; Left side, Bottom Bar, Lower Third, Hymn on the stream). The
   preview uses a slide from the open service.
2. **Click** a box to select it, **drag** it to move it, drag its **corner**
   to resize it. Arrow keys nudge it.
3. On the right set the font, size, colour, bold, italic and alignment, or
   untick **Show this element**.
4. **Make this the default** keeps the layout as it is now as the parish's
   default (shared with every computer). **Reset element** and **Reset …
   to the default** go back to it; **Built-in layout** goes back to the
   layout the app comes with.

On slides without a title or section heading (most prayers), the text box
grows up into their space, even when you've left a gap between the boxes.

The sanctuary's **Hymn** sets out hymn verses: where the verses go, their
font and size, and the small caption at the bottom left. Its **Hymn title**
and **Hymn number** start hidden; tick **Show this element** to put them at
the top of every hymn slide. Each slide stays a stanza, as the hymn was laid
out in the Editor.

On the stream's **Bottom Bar**, the gold box holds a psalm's title only
(during the Eucharistic Prayer the camera covers the top of the picture),
and the psalm's **Musical setting image** sits under it, 700 wide. The
sanctuary's **Title** slide sets its heading and title together in the
middle of the glass.

### Lines, line breaks and indents

Pick a slide type (for the live stream: Left side, Bottom Bar, Lower Third,
Hymn) and, under the element settings on the right, **Lines, line breaks
and indents on … slides** sets:

* **Lines per slide.** The sanctuary holds 9 lines (the size of the
  Confession's slides) unless you change it. The stream fits what its text
  box holds.
* **Line breaks:** keep the Prayer Book's lines, or run a paragraph's lines
  together.
* **Hanging indent for long lines,** as the Prayer Book prints the Creed
  and the psalms.
* **Indent every other psalm verse:** the second verse on each slide (and
  the fourth …) is indented a step. On unless you turn it off.

Slides are fitted for you. A slide that's a little long shrinks slightly;
one that would need to shrink more than about 10% is split at the end of a
line or at punctuation, and a short response stays with the words it
answers.

## Your own background pictures

Import pictures in **Library → Media**, then choose them in an item's
**Appearance → More… → Background**, or select a picture in Media and use
it as the background of the selected item.
