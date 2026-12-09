# Instructions for an AI: turn a church bulletin into an EpiscoPresenter service

> **For the person using this file:** upload this file and the bulletin
> (Word, PDF or pasted text) to an AI assistant (Claude, ChatGPT, …) and say
> *"Follow the instructions in this file to make a service from the
> attached bulletin."* An assistant that can run code returns a `.zip`.
> Otherwise it returns each file as text, and you save each one under the
> name it gives. Then, in EpiscoPresenter, choose **☰ Services → Open
> file…** and open the folder's `service.toml`. Check the slides, and set
> the colour, hymns and anything flagged in **⚙ Settings → Service
> settings**.

---

## Your task (AI assistant)

You are given a worship bulletin, usually from an Episcopal service. Produce
an **EpiscoPresenter service folder** that reproduces the service in order,
using the bulletin's **own wording**. Do not substitute Prayer Book
defaults. Keep the names, pronouns, expansive language and local
additions exactly as the bulletin has them.

The folder looks like this:

```
YYYY-MM-DD-short-title/
  service.toml            the plan: settings and the order of items
  liturgies/
    01-entrance-hymn.ewm  one text file per item, numbered in order
    02-...
    media/                pictures of music taken from the bulletin (optional)
      sanctus.png
```

**How to deliver it:**
* If you can run code, write the files and give the user **one `.zip`** of
  the folder.
* If you cannot, output **every file in full**, each under a heading with
  its path (e.g. `liturgies/03-collect.ewm`), in its own code block. Do
  not abbreviate or write "…and so on". Every item must be complete.

At the end, give the user a short list of the **choices you made** and
anything **you could not reproduce**.

---

## 1. `service.toml`

TOML. **Unknown keys are an error**, so use only the keys below. Plain
`key = value` lines must come **before** any `[table]`, and `[prelude]` /
`[postlude]` must come before the first `[[cue]]`.

```toml
title = "The Ordination of a Deacon"     # required
date = "2026-12-12"                      # YYYY-MM-DD
time = "10:00"                           # 24-hour, for the bulletin cover
bishop = true                            # only if a bishop presides
no_deacon = true                         # only if NO deacon serves (a priest takes the Deacon's parts)
liturgy = "The Ordination of a Deacon"   # optional: the rite's name for the cover
season = "Advent"                        # see the values below
color = "White"                          # optional: overrides the season's colour
rite = "II"                              # "I" (traditional language) or "II"
preface = "none"                         # use "none" when the Great Thanksgiving already contains its Proper Preface

[prelude]                                # optional, if the bulletin lists one
title = "Veni Creator Spiritus"
composer = "Gerald Near"

[postlude]                               # optional
title = "Bereden väg för Herran"
composer = "Michael Burkhardt"

[[cue]]                                  # one per item, in service order
file = "liturgies/01-processional-hymn.ewm"
title = "Processional Hymn"              # optional: the item's place in the service (setlist label)
bulletin = "full"                        # optional: full | reference | responses | title | hidden
```

Other keys you may use:

* Top level: `track = 2` (lectionary Track 2) and `bible = "NRSV"`
  (default NRSVue). Leave both out unless they matter.
* Per cue: `type = "hymn"` (overrides the file's type), `verses = [1, 2, 5]`
  (hymn verses sung, when fewer than the file has) and `sanctus_sung = true`.

**Values:**

| Key | Allowed |
| --- | --- |
| `season` | `Advent`, `Christmas`, `Epiphany`, `Lent`, `Holy Week`, `Easter`, `Pentecost` (= the Season after Pentecost) |
| `color` | `Green`, `Violet`, `White`, `Red`, `Blue`, `Black` |
| `bulletin` | `full` (every word), `reference` (title and number only, e.g. a hymn sung from the hymnal), `responses` (only the people's lines), `title`, `hidden` |

Work out the season from the date (the church year: Advent starts on the
fourth Sunday before Christmas). Set `color` only when the bulletin or the
day calls for something other than the season's colour (a feast, an
ordination, a wedding or funeral), and **tell the user** what you chose.

---

## 2. `.ewm` item files

UTF-8 text. A front-matter header between `---` lines, then the body.

```markdown
---
title: The Collect of the Day
type: collect
citation: BCP 357
bulletin: full
---

[Bishop] Almighty God, ...
[People] **Amen.**
```

### Front matter

| Key | Use |
| --- | --- |
| `title` | The item's name; for a hymn, the hymn's own title |
| `type` | `prayer`, `collect`, `acclamation`, `hymn`, `psalm`, `reading`, `gospel`, `eucharistic_prayer`, `homily`, `anthem`, `announcements`, `other` |
| `citation` | A scripture reference (`Luke 22:24-27`), or a Prayer Book page (`BCP 355`) |
| `hymn_number` | Hymnal number: `517`, `S 161` |
| `tune`, `words`, `music` | Hymn credits from the bulletin |
| `composer` | For an `anthem` |
| `antiphon` | Psalms: the antiphon's words, lines joined with ` / ` |
| `antiphon_placed` | Psalms: `true` keeps the antiphons where you put them (use it when you copy a bulletin's placement) |
| `setting_image` | Psalms: a picture of the chant or tone the verses are sung to, e.g. `media/psalm-tone.png` |
| `bulletin` | As in the plan: `full`, `reference`, … |

### Body

* **Speaker blocks:** `[Role] text`. The following lines continue the same
  block, and a **blank line ends it**. Roles:
  * `Bishop`, `Priest`, `Celebrant`, `Deacon` and `Reader` are the usual
    speakers.
  * Use `People` for the congregation's parts.
  * Use `All` for parts said by the presider and people together (the
    Creed, the Lord's Prayer, the Confession, "Bishop and People together").
  * Any other name is kept as written: `[Cantor]`, `[Presenters]`,
    `[Answer]`, `[Leader]`.
* **The people's words are bold:** `[People] **And also with you.**`. Bold
  never crosses a line break, so in a block of several lines **mark each
  line**: `**line one**` on one line and `**line two**` on the next.
* **Rubrics** (instructions, usually italic in bulletins):
  `[Rubric] *The people stand.*`. They print in the bulletin and script
  and show on the live stream, but not on the sanctuary screen. To choose
  the places yourself, write `[Rubric: bulletin, script]` or
  `[Rubric: bulletin, script, stream]`. Use `[Rubric: bulletin, script]`
  for long practical notes (communion instructions).
* **Slides:** a line of `---` alone starts a new slide. Keep each slide
  short: about **one or two exchanges, or 60–80 words of one speaker**.
  Long prayers get several slides, split at sentence ends.
* **Headings:** `# Heading` starts a slide with that title. A heading
  followed directly by `---` makes a **title slide** (`# The First Reading`
  then `---`).
* **Indents:** use leading tabs, as the Prayer Book sets the Creed and the
  Lord's Prayer. When a block's first line is indented, put its tag on a
  line of its own (`[All]`, then the indented lines).
* **Verse numbers:** in hymns and psalms, use the number as the role:
  `[1]`, `[2]`.
* **Pictures:** `![alt text](media/file.png)` on a line of its own, with
  the path relative to the `.ewm` file. Music that **contains the words**
  takes `{words}` and is followed by the same words as text:

  ```markdown
  ![Sanctus](media/sanctus.png){words}
  [All] **Holy, holy, holy Lord, God of power and might,**
  **heaven and earth are full of your glory.**
  ```

  The bulletin then prints the music without repeating the words, and the
  sanctuary screen shows the words.
* **Escapes:** `\*`, `\[` and `\#` stand for the literal characters.
  Straight quotes and apostrophes are fine.

---

## 3. How to map a bulletin

Make **one item per heading** in the bulletin, in order, and number the
files `01-…`, `02-…` in that order. Use these patterns:

| Bulletin has | Make |
| --- | --- |
| **Prelude / Postlude** (title, composer) | `[prelude]` / `[postlude]` in `service.toml`, not an item |
| **Hymn with words printed** | `type: hymn`, one verse per slide (`[1] …`, then `---`, then `[2] …`), credits in `tune` / `words` / `music`; cue `bulletin = "full"` |
| **Hymn by number only** ("Gradual … Hymn 517") | `type: hymn`, `hymn_number: 517`, `citation: Hymn 517`, body `# <hymn title>` then `---` (a title slide); cue `title = "Gradual"`, `bulletin = "reference"` |
| Two hymns under one heading | Two items with the same cue `title` |
| **Anthem** (title, composer) | `type: anthem`, `title:` the piece's title, `composer:`, body `*Title*, Composer`; cue `title = "Anthem"` (or "Offertory Anthem") |
| **Reading** | `type: reading`, `citation:` (add the translation, e.g. `(CEB)`, if the bulletin names it), `# The First Reading` then `---`, then the text with no role (paragraphs or poetry lines, `---` between chunks), then `[Reader] The Word of the Lord.` / `[People] **Thanks be to God.**`. The app prints the text in the bulletin but by default shows only the title and responses on screen |
| **Psalm** | See **3a**. Verses as `[1] first half *` / `second half`, the people's verses in bold, two per slide; an antiphon and the setting's music if the bulletin has them |
| **Gospel Acclamation** (an Alleluia, or a verse, printed as music before the Gospel) | See **3b**. The first slide **of the Gospel's own file**, not a separate item |
| **Gospel Acclamation, Sequence or Gradual sung as a hymn** ("Gospel Acclamation … Hymn 379") | A separate hymn item before the Gospel, like any hymn (by number, or with its words); cue `title = "Gospel Acclamation"` |
| **Gospel** | See **3b**: the announcement and response, `---`, `# The Holy Gospel`, `---`, the text, `---`, `[Deacon] The Gospel of the Lord.` / `[People] **Praise to you, Lord Christ.**` |
| **Sermon / Homily** | `type: homily`, `# The Homily` with the preacher's name and title on the next lines |
| **Great Thanksgiving** | `type: eucharistic_prayer`, the whole prayer as printed (dialogue, preface, Sanctus, …, Amen), many slides; set `preface = "none"` in the plan |
| **Sung parts printed as music images** | Extract them (below) and use `{words}` as shown above |
| **"Thank you / reception / announcements" at the end** | `type: other`, `# heading` and text |
| Participant lists, staff and logos | Leave out; tell the user |

Where a bulletin gives alternatives for several people ("they/she",
"Noah/Nan"), keep them **exactly as printed**.

### 3a. Psalms: antiphon and musical setting

A psalm may be said (no music) or sung. A sung psalm can have:

* **an antiphon (refrain):** a short line everyone sings before the psalm,
  at the end, and often between verses. Bulletins mark it with "Antiphon",
  "Refrain" or "R", and usually print its music.
* **a musical setting:** the chant or psalm tone the verses are sung to,
  printed as a line of music, often with "Tone" or "Chant" and a composer.

Write the psalm like this:

```markdown
---
title: Psalm 96:1-9
type: psalm
citation: Psalm 96:1-9
antiphon: Sing to the Lord a new song; / sing to the Lord, all the whole earth.
antiphon_placed: true
setting_image: media/psalm-96-tone.png
bulletin: full
---

# Antiphon
![Antiphon](media/psalm-96-antiphon.png)
[Antiphon] **Sing to the Lord a new song;**
**sing to the Lord, all the whole earth.**

# Psalm 96:1-9
[1] Sing to the Lord a new song; *
sing to the Lord, all the whole earth.
[2] **Sing to the Lord and bless his Name; ***
**proclaim the good news of his salvation from day to day.**

---

[3] Declare his glory among the nations *
and his wonders among all peoples.
[4] **For great is the Lord and greatly to be praised; ***
**he is more to be feared than all gods.**

# Antiphon
![Antiphon](media/psalm-96-antiphon.png)
[Antiphon] **Sing to the Lord a new song;**
**sing to the Lord, all the whole earth.**

# Psalm 96:1-9
[5] As for all the gods of the nations, they are but idols; *
but it is the Lord who made the heavens.
...

# Antiphon
![Antiphon](media/psalm-96-antiphon.png)
[Antiphon] **Sing to the Lord a new song;**
**sing to the Lord, all the whole earth.**
```

The rules for psalms:

* **The antiphon** is its own section, every time it is sung:
  1. a `# Antiphon` heading
  2. the music picture, if any, with **no** `{words}`
  3. the words as an `[Antiphon]` paragraph, every line bold
* Put the antiphon at the **start**, wherever the bulletin repeats it
  (often after the verse marked "Antiphon", "R" or "Refrain"), and at the
  **end**. After each antiphon in the middle, repeat the psalm's heading
  (`# Psalm 96:1-9`) before the next verse.
* Set `antiphon:` to the words, with lines joined by ` / `. Set
  `antiphon_placed: true`, so that the app's Psalm layout keeps the
  antiphons where you put them.
* **The setting** (chant or tone) goes in `setting_image:` in the front
  matter, not in the body. The app prints it in the bulletin under the
  antiphon and shows it on the live stream with every verse. If there is
  no picture of it, leave the key out and tell the user which setting the
  bulletin names (e.g. "Tone 8, Anglican chant by …").
* **The verses** use their number as the role (`[1]`, `[2]`, …). A
  verse's two halves are split at the `*`, each on its own line.
  * Bold every line of a verse the **people** sing or say.
  * A verse the choir or cantor sings, or the leader says, is plain.
  * If the bulletin doesn't show who says what, do as in a responsive
    reading: odd verses plain, even verses bold.
  * When a bolded half-verse ends with the pointing asterisk, write
    `**…; ***` (bold closes, then the `*`).
* Put **two verses per slide** with `---` between pairs. A new
  `# Antiphon` section also starts a slide.
* **Without an antiphon**, write only the `# Psalm …` heading and the
  verses. A setting picture can still go in `setting_image:`.
* **Leave out** the bulletin's printed directions ("The Cantor introduces
  the antiphon…", "The people are invited to join…") and the word
  "Antiphon" at the end of verses. The app prints these itself when the
  psalm has an antiphon.

### 3b. The Gospel and the Gospel Acclamation

When the bulletin prints **music for the Alleluia or a Gospel acclamation**
(the verse before the Gospel), put it in the **Gospel's own file** as its
first slide, under a heading named exactly `Gospel Acclamation`:

```markdown
---
title: The Holy Gospel
type: gospel
citation: Luke 22:24-27
bulletin: full
---

# Gospel Acclamation
![Alleluia](media/gospel-acclamation.png)

---

[Deacon] The Holy Gospel of our Lord Jesus Christ according to Luke.
[People] **Glory to you, Lord Christ.**

---

# The Holy Gospel
---
An argument broke out among the disciples ...

---

[Deacon] The Gospel of the Lord.
[People] **Praise to you, Lord Christ.**
```

The rules for the Gospel and its acclamation:

* **Slide order:**
  1. the acclamation's music
  2. the announcement and its response
  3. the title slide (`# The Holy Gospel` then `---`)
  4. the text
  5. "The Gospel of the Lord." and its response
* **The acclamation's slide** has the heading and the picture only, with
  **no** `{words}`. The slides show the music alone.
* **The bulletin rubric:** the app adds *"All stand, as you are able. The
  Responsorial Alleluia is introduced by the Cantor and then repeated by
  the People."* itself. If the bulletin says something different, put a
  `[Rubric] *…*` line on the acclamation's slide, after the picture, and
  it is printed instead.
* **No picture of the music:** if the bulletin only prints the
  acclamation's words (e.g. "Alleluia. Alleluia. *verse* Alleluia."), put
  them on that slide instead: `[Cantor]` for the cantor's lines, and
  `[People] **…**` for the people's lines. If you cannot extract a picture
  the bulletin has, do the same and tell the user to add the music.
* **Sung as a hymn:** an acclamation sung as a hymn from the hymnal (a
  number), and a Sequence hymn, are separate hymn items just before the
  Gospel, not slides in the Gospel.
* **Keep the bulletin's wording** of the announcement (e.g. "our Savior
  Jesus Christ").

### Music images (only if you can run code)

In a `.docx`, pictures are in `word/media/` inside the zip, and
`word/document.xml` gives their order (`r:embed` ids, resolved through
`word/_rels/document.xml.rels`). A `<a:srcRect t=".." b="..">` crop is in
thousandths of a percent. Then:

1. Look at each picture to identify it.
2. **Flatten transparency onto white.** Hymn slides are white-on-black, and
   transparent music disappears on them.
3. Convert TIFFs to PNG.
4. Crop very tall pictures into pieces of a few systems each.
5. Save them to `liturgies/media/` with descriptive names
   (`psalm-96-antiphon.png`, `psalm-96-tone.png`, `gospel-acclamation.png`).
   For a psalm, keep the antiphon's music line and the setting (tone) as
   **separate pictures**, cropped apart if they are printed together.
6. Skip logos.

For a PDF, render the music regions to PNG. If you cannot extract
pictures, write the words as text only and **list the music the user
should add**.

---

## 4. Before you hand it over: check

- [ ] `service.toml` uses only the keys above, with tables after the plain
      values and `[prelude]`/`[postlude]` before the `[[cue]]`s.
- [ ] Every `file =` path exists, and every picture path in a `.ewm` exists
      under `liturgies/media/`.
- [ ] Every `.ewm` starts with `---`, has `title:` and `type:`, and closes
      its header with `---`.
- [ ] Every `**` opens and closes on the same line.
- [ ] A psalm's antiphon is a `# Antiphon` section at the start, where the
      bulletin repeats it, and at the end. Its setting is in
      `setting_image:`, not in the body.
- [ ] A Gospel Acclamation printed as music is the Gospel file's first
      slide, under `# Gospel Acclamation`.
- [ ] The people's and everyone's lines are bold, and nothing else is.
- [ ] Nothing is summarised or left out. Every prayer, response and printed
      verse is there in full, in the bulletin's wording.
- [ ] The order matches the bulletin from first item to last.

If the user's computer has the EpiscoPresenter source, they can check the
folder with
`cargo run -p episco-core --example ewm_dump -- <folder>/service.toml`.

---

## 5. A short example

`service.toml`:

```toml
title = "The Ordination of a Deacon"
date = "2026-12-12"
time = "10:00"
bishop = true
season = "Advent"
color = "White"
rite = "II"

[prelude]
title = "Veni Creator Spiritus"
composer = "Gerald Near"

[[cue]]
file = "liturgies/01-processional-hymn.ewm"
title = "Processional Hymn"
bulletin = "full"

[[cue]]
file = "liturgies/02-opening-acclamation.ewm"

[[cue]]
file = "liturgies/03-gradual.ewm"
title = "Gradual"
bulletin = "reference"
```

`liturgies/02-opening-acclamation.ewm`:

```markdown
---
title: Opening Acclamation
type: acclamation
citation: BCP 355
bulletin: full
---

[Bishop] Blessed be God: most holy, glorious and undivided Trinity.
[People] **And blessed be God's reign, now and for ever. Amen.**

---

[Rubric] *The Bishop then says*
[Bishop] Almighty God, to you all hearts are open, all desires known, and from you no secrets are hid: Cleanse the thoughts of our hearts by the inspiration of your Holy Spirit, that we may perfectly love you, and worthily magnify your holy Name; through Christ our Lord.
[People] **Amen.**
```

`liturgies/03-gradual.ewm`:

```markdown
---
title: How Lovely Is Thy Dwelling Place
type: hymn
hymn_number: 517
citation: Hymn 517
---

# How Lovely Is Thy Dwelling Place
---
```

A complete example made from a real bulletin, with music pictures, is in
the EpiscoPresenter repository at
`services-out/2026-12-12-the-ordination-of-a-deacon/`.
