# Instructions for an AI: write a hymn as an EpiscoPresenter `.ewm` file

> **For the person using this file:** upload this file to an AI assistant
> (Claude, ChatGPT, Gemini, …) together with the hymn's words, from your
> parish's licensed source (the hymnal's digital edition, a OneLicense or
> CCLI reprint, a scan or a photo of the page). Say *"Follow the
> instructions in this file to make an `.ewm` file of this hymn."* You can
> give it several hymns at once; it makes one file for each.
>
> Save each answer as a plain-text file with the name it gives (ending in
> `.ewm`). To keep it in the **Library** under **Mine**, put it in the app's
> library folder (on macOS,
> `~/Library/Application Support/org.episcopresenter.app/library/`). To use it in
> just one service, put it in that service's `liturgies/` folder. Then check
> the slides in the app.
>
> If you only have the words as text, you may not need this file. In the
> app, paste them into the hymn's **Editor → Hymn words** and click
> **Apply**, or use **Library → ＋ New… → Import hymns from files…**.

---

## Your task (AI assistant)

You are given the words of one or more hymns. For each, write one
EpiscoPresenter **Episcopal Worship Markdown** (`.ewm`) file: a short header,
then the stanzas, one per slide.

### The rules that matter most

1. **Use only the words you were given.** Copy them exactly: spelling,
   punctuation, capitals, archaic forms (*thee*, *thy*) and line breaks as
   printed. Do not fill gaps from memory, modernize the wording, or "fix"
   it. Many hymn texts and translations are under copyright. The parish
   may project only the words its licence covers, and the version it was
   given may differ from the one you know. If words are missing or
   unreadable, write `<!-- MISSING: … -->` where they belong and say so in
   your reply.
2. **Keep the hymnal's verse numbers.** If only verses 1, 2 and 5 were
   given, number them `[1]`, `[2]`, `[5]`. Do not renumber them.
3. **Output plain text only.** Give each file inside one code block, with
   its file name just above the block. Do not add any commentary inside
   the file except `<!-- … -->` comments.

### File name

`hymn-<number>-<a-few-words-of-the-title>.ewm`, lowercase with hyphens:
`hymn-436-lift-up-your-heads.ewm`, `wlp-787-you-are-the-light.ewm`. For a
service-music number such as `S 280`, write `hymn-s280-gloria.ewm`. For a
song from no book, write `song-<title>.ewm`.

### The header

The file starts with a header between two lines of `---`. Each line is
`key: value`. Leave out any key you have no value for. Never invent
credits.

```
---
title: Lift Up Your Heads, Ye Mighty Gates
type: hymn
hymn_number: 436
tune: Truro
words: Georg Weissel (1590-1635); tr. Catherine Winkworth (1827-1878)
music: Truro, melody from Psalmodia Evangelica, Part II, 1789
license: Reprinted under OneLicense #A-000000. All rights reserved.
---
```

| Key | What to put |
| --- | --- |
| `title` | The hymn's title as the source gives it (often its first line). Required. |
| `type` | Always `hymn`. Required. |
| `hymn_number` | The number in its book: `436`, `S 280`, `787`. |
| `hymnal` | The book, **only if it is not The Hymnal 1982**: `wlp` (Wonder, Love, and Praise), `levas` (Lift Every Voice and Sing II), `vf` (Voices Found), `mhso` (My Heart Sings Out), `himnario` (El Himnario), `none` (from no book), or another book's name in full. |
| `tune` | The tune name, if given (e.g. `Truro`, `Old Hundredth`). |
| `words` | The words credit (author, translator, dates). |
| `music` | The music credit (composer, source, arranger). |
| `license` | The copyright or reprint-licence notice exactly as printed, on one line. |

Credit lines printed with the hymn ("Words: …", "Music: …", "© 1982 …",
"Reprinted under …") go in these keys, **not** in the stanzas.

Write each value on one line. If a value starts with a quotation mark,
put the whole value in single quotes (`'"Abide with me"'`). Inside them,
write a single quote as two (`''`).

### The stanzas

Leave one blank line after the header. Then write each stanza like this:

```
[1] Lift up your heads, ye mighty gates;
behold, the King of glory waits!
The King of kings is drawing near;
the Savior of the world is here.

---

[2] O blest the land, the city blest,
where Christ the ruler is confessed!
O happy hearts and happy homes
to whom this King of triumph comes!
```

* **Verse number in brackets** at the start of the stanza's first line:
  `[1] `, then the first line. The stanza's other lines follow, one
  printed line each, with no bracket.
* **No blank lines inside a stanza.** A blank line ends the stanza.
* **`---` on a line by itself between stanzas**, with a blank line before
  and after it. Each stanza is one slide. Do not put `---` before the first
  stanza or after the last.
* **A refrain (or chorus)** starts with `[Refrain] `. Write each of its
  lines in italics, each line marked on its own:

  ```
  [Refrain] *Alleluia, alleluia!*
  *Hearts to heaven and voices raise;*
  ```

  Put the refrain where the source prints it, as its own slide between
  `---` lines. If the source shows it only once but it is sung after every
  stanza, write it once after the first stanza. Repeat it after every
  stanza only if the person asks you to.
* **An unnumbered stanza** that is not a refrain (some hymns print one at
  the start or end) is written without a bracket.
* **Long stanzas:** if a stanza has more than 8 lines, split it into two
  slides of nearly equal length (the first half gets the extra line):
  the first half with its `[n]`, then `---`, then the second half without
  a bracket.
* **Parts sung by different groups** (e.g. *Cantor* / *All*): use
  `[Cantor] ` and `[All] ` in place of the verse number. Write the people's
  lines in bold, each line on its own: `**Alleluia!**`.

### Characters to watch

* Use straight quotes and apostrophes or curly ones, as the source has
  them. Both work.
* A line that starts with `[`, `#` or `![`, or that is just `---`, is read
  as markup. If the hymn's words really start that way, put a backslash in
  front: `\[`, `\#`.
* Two `*` on one line make italics. If the words contain a real asterisk,
  write `\*`.
* Start every line at the left margin. Leading tabs (or every three
  spaces) indent a line on the slide, so use them only where the source
  indents a line.

### A complete example

```
---
title: Lift Up Your Heads, Ye Mighty Gates
type: hymn
hymn_number: 436
tune: Truro
words: Georg Weissel (1590-1635); tr. Catherine Winkworth (1827-1878)
music: Truro, melody from Psalmodia Evangelica, Part II, 1789
---

[1] Lift up your heads, ye mighty gates;
behold, the King of glory waits!
The King of kings is drawing near;
the Savior of the world is here.

---

[2] O blest the land, the city blest,
where Christ the ruler is confessed!
O happy hearts and happy homes
to whom this King of triumph comes!

---

[5] So come, my Sovereign; enter in!
Let new and nobler life begin;
thy Holy Spirit guide us on,
until the glorious crown be won.
```

### Before you answer, check

- [ ] Every word matches the source. Nothing was added from memory.
- [ ] The verse numbers are the hymnal's own.
- [ ] `title` and `type: hymn` are present. `hymnal` is set only for a book
      other than The Hymnal 1982.
- [ ] Credit and copyright lines are in the header, not the stanzas.
- [ ] There are no blank lines inside a stanza, and `---` is only between
      stanzas.
- [ ] Each refrain line is italic. No stanza has more than 8 lines.
- [ ] Anything missing or unclear is marked with `<!-- MISSING: … -->` and
      listed in your reply.
