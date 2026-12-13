# Plan: long hymn verses take two slides on the sanctuary

Status: **built**, with the changes in *As built* at the end.

A hymn's verses are large, bold and centred on the sanctuary screen, one
verse a slide. A long verse (an eight- or ten-line verse, or one with long
lines that wrap) has to shrink to fit the box, so it can be hard to read
from the back of the church. This plan splits such a verse over two slides
**on the sanctuary only**. The live stream keeps the verse whole, and the
bulletin and script print it as before.

## How it works today

* **Pasting a hymn** (Editor → Hymn words → Apply, and Import hymns) splits a
  verse of **more than eight lines** into two halves. It does this by
  writing a slide break that applies to **both screens** into the hymn's
  file (`hymn_blocks` in `crates/episco-core/src/hymn.rs`, `max_lines: 8`).
  The second half has no verse number. Verses of eight lines or fewer are
  never split, however long their lines are.
* **The sanctuary's hymn slides aren't fitted at all.** `fit.rs` lists
  `sanctuary.hymn` as kept as written (`slide_type` returns it, but it isn't
  in `TEXT_BOXES`, so `capacity` returns `AS_WRITTEN`). A long verse
  shrinks to fit (`autoFit` in `ui/js/render.js`). The Layout tool hides
  **Lines per slide** for this slide type (`asWritten` in
  `ui/js/control/layouts.js`).
* **A per-screen break already exists.** A slide break can be **Sanctuary
  only** (`--- sanctuary`, `Block::OutputBreak`). When one is placed inside
  a verse, the stream joins the two halves back into one verse (`rejoin` in
  `fit.rs`). So the parish can already split a verse by hand. It just
  isn't done automatically, and it's fiddly to do.
* **Next steps through both screens together.** A step begins wherever
  either screen begins a slide, and the other screen holds its slide
  (`fit()`). The sanctuary showing a verse's second half while the stream
  holds the whole verse already works, and the Slides tab marks it *holds*.

## What changes

### 1. The sanctuary fits hymn verses (the core change)

Make `sanctuary.hymn` a fitted slide type, with a hymn-specific way of
splitting:

* **When a verse is split:** when it takes more than **8 lines** on the
  sanctuary. A line that wraps counts as two, measured at the hymn box's
  width and type size (1700 px wide at 76 px, so about 44 characters a
  line). Unlike prayers, there is no 10% slack: the limit is exact.
* **Where it splits: into even halves, never mid-line.** A 10-line verse
  becomes 5 + 5, and 9 lines become 5 + 4 (the longer half first). A verse
  too long even for two slides becomes three even parts. The split moves by
  a line, at most, to land after a line that ends a sentence or clause
  (`.` `;` `:` `!` `?`), or else at a couplet boundary (after an even
  line). The general fitter fills a slide and puts the rest on the next,
  which would give hymns a 9 + 1 split. That suits prayers but not verses.
* **Refrains** follow the same rule.
* **Breaks the parish placed themselves still win.** A **Sanctuary only**
  or **Both screens** break inside a verse is kept, and the rule only
  splits a part that is still too long.
* **Not affected:** pictures of the music (only text is fitted), made
  slides, and a hymn's words said rather than sung (the Sanctus said, on a
  prayer's layout).
* **Verses not sung** (To do → verses) are left out before fitting, as now,
  so only the verses sung are split.

In `crates/episco-core/src/fit.rs`:

* add `("sanctuary.hymn", 1700.0, 920.0, 76.0, false)` to `TEXT_BOXES` (the
  box in `ui/js/templates.js`);
* give `Capacity` a `balance: bool`, set for `sanctuary.hymn`, with
  `slack: 1.0` and a default of 8 lines (a constant, `SANCTUARY_HYMN_LINES`);
* in `layout()`, a too-long slide with `balance` goes to a new
  `balanced(parts, cap)` instead of `split()`. It works out how many slides
  are needed and divides the lines evenly, with the nudge described above.
  It falls back to `split()` for a single line too long for a slide.

The stream's slides are built separately (`layout(…, Output::Stream, …)`),
so they don't change. The steps then come out of `fit()` as they do today.

### 2. Stop splitting at paste time

Pasting a hymn no longer writes a break into a long verse (the editor sends
`max_lines: 0`, and `HymnOptions::default()` becomes 0). The verse stays
whole in the file, so each screen decides for itself:

* the sanctuary splits it by rule 1;
* the stream keeps it whole where its box holds it (it packs and splits by
  its own room, as now);
* the bulletin and script print one verse with its number, not a numbered
  half and an unnumbered half.

**Hymns already in the library and in services** keep their written breaks.
With rule 1 they still look right on the sanctuary: each half is under the
limit and stays as written. To tidy them, the Editor's hymn panel gets
**Join split verses**. It removes a both-screens break between a numbered
paragraph and the unnumbered one after it when there's no blank verse
between them, and rule 1 then splits the joined verse again on the
sanctuary only. This is optional and per hymn. Nothing is rewritten
without the parish asking.

### 3. The parish's controls

* **Layout tool → Sanctuary → Hymn:** show **Lines per slide** (now
  hidden), with the placeholder *8 (longer verses are split in two)*. Add
  **Split long verses** (on by default) so the old behaviour (a verse a
  slide, shrinking to fit) can come back. Stored like the other slide type
  options in the parish's layout file (`max_lines`, and a new `split`
  option read in `capacity`). Update the help text there to describe the new
  behaviour.
* **One hymn:** the existing **Sanctuary only** slide break still lets the
  parish choose exactly where a particular verse splits. No new per-hymn
  setting is planned unless the parish asks for one (see *Questions*).

### 4. What the operator sees

* **Slides tab:** the verse's two halves are two steps. On the second, the
  stream is dimmed and marked *holds*, as already happens elsewhere.
* **Tablets and the remote** use the same steps, so nothing changes there.
* **Library and Editor previews** show the sanctuary's halves (they are
  built from the fitted cue).
* **Bulletin and script:** unchanged by rule 1. After step 2, new hymns
  print each verse whole.

## Order of work

1. **`fit.rs`:** the `sanctuary.hymn` capacity and `balanced()`, with unit
   tests:
   * a 10-line verse becomes 5 + 5 on the sanctuary and one slide on the
     stream, which holds;
   * an 8-line verse stays whole;
   * a 7-line verse whose long lines wrap to 9 rows is split;
   * a split moves to a line ending in a full stop next to the middle;
   * a refrain is split the same way;
   * a **Sanctuary only** break the parish placed is kept;
   * verses not sung are left out first;
   * music pictures and made slides are untouched;
   * the Sanctus said is untouched.
2. **`service.rs`:** confirm `fit_slides` needs no change beyond the new
   capacity, and add a service-level test: a hymn cue's `slides` and
   `stream_at`.
3. **Layout tool** (`layouts.js`, `templates.js` `typeOptions`, `fit.rs`
   `capacity`): **Lines per slide** and **Split long verses** for the
   sanctuary hymn.
4. **Paste:** `max_lines: 0` by default (`hymn.rs`, `editor.js`, the hymn
   import in `library.rs`). Update the tests that expect the paste-time
   split.
5. **Join split verses** in the Editor's hymn panel (`hymn.rs` function and
   a `library.rs` command, with a test).
6. **Docs:** `docs/layouts.md` (how much a slide holds),
   `docs/library.md` and `wiki/Editing-Items.md` (the hymn section's
   *Stanzas over eight lines are split over two slides*),
   `docs/ewm-format.md`.
7. **Try it** with real hymns in the app on both screens: an 8.8.8.8 D
   hymn, a hymn with a refrain, and a hymn pasted before this change.

Steps 1–3 deliver the feature. Steps 4–5 tidy the files and the bulletin,
and can follow separately.

## Questions for the parish

1. **The limit:** 8 lines (what pasting uses today), or 9? The box holds
   about 9½ lines at full size, so 9 keeps more verses whole, and 8 gives
   larger text.
2. **A mark on the first half?** For example a small *…* at the bottom, so
   the congregation knows the verse goes on. The plan leaves it out (the
   sanctuary shows no verse numbers either) unless you want it.
3. **Per-hymn choice:** is the parish-wide setting plus the existing
   **Sanctuary only** break enough, or do you want a per-hymn **Keep verses
   whole on the sanctuary** tick box?

## As built

The parish's answers changed the plan:

* **Six lines, not eight.** `SANCTUARY_HYMN_LINES` is 6. **Lines per
  slide** for the sanctuary's Hymn slide type changes it.
* **The Editor wraps a hymn's lines as the sanctuary does.** A hymn's words
  are shown in a monospace font, as many characters to a line as the
  sanctuary's line holds (`hymn_sanctuary_layout`, 44 at the default size).
  The sanctuary itself now wraps a hymn's lines at those same whole words
  (`wrapLine` in `ui/js/templates.js`, used by `render.js`) instead of
  wherever the font falls. A row too wide for the font shrinks the text. The
  measure in `fit.rs` (`wrapped_rows`) counts the same rows, so the Editor,
  the split and the screen agree.
* **The parish chooses where a verse splits.** In the Editor a dashed line
  marks where the sanctuary begins its next slide inside a verse.
  **✂ Next slide here** (beside a verse) puts a **Sanctuary only** break at
  the line the cursor is in, with the verse number on both halves, so the
  stream and verse selection keep the verse whole. Deleting that break row
  joins the halves again. The same applies to the both-screens break that
  pasting used to put in a long verse. This replaces the planned **Join
  split verses** button.
* **Pasting no longer splits a verse** (`HymnOptions::default()` is
  `max_lines: 0`), as planned.
* **Not built:** a **Split long verses** on/off switch (set **Lines per
  slide** high to keep verses whole), and a mark on the first half (left
  out, as planned).
