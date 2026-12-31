# Plan: the parish edits how names are read into the prayers

Status: **replaced by markers** (see *Changed: markers instead of the Wording screen* at the end). The *How names are read* settings were kept. It follows *names in the Prayers of the People*
(`docs/prayer-names-plan.md`, built).

Today the words around the names are fixed in EpiscoBulletin's texts, e.g.
Form III's `{{sick:, especially N.|}}`. A parish can change them only by
making a copy of the whole form in the Library and editing the
placeholders by hand. This plan gives it a screen to change them, and a few
parish-wide settings for how names are read.

## What stays as it is

* **A place with no names reads exactly as the Prayer Book.** The
  "without names" wording cannot be changed on the new screen. (A parish
  copy of a form can still change anything, as today.)
* The prayer list, its groups, weeks, checking and the weaving itself.
* A service whose prayers were edited by hand still asks before they are
  rebuilt.

## 1. The Wording screen

Opened from **Names…** beside the Prayers of the People choice (Service
settings), from **Prayer list… → Wording…**, and from a Prayers of the
People form in the Library. It shows one form at a time (a form picker at
the top: Forms I–VI, Rite I, and the parish's own copies).

Each petition with a place for names is one row:

| | |
| --- | --- |
| **The petition** | the full sentence, with the place shown as a box, e.g. *Have compassion on those who suffer from any grief or trouble* ▢ *;* |
| **With names** | an editable line, with **N.** where the names go: *, especially N.* |
| **Names read here** | the groups, as tick boxes (the sick, the departed, …), in the order they are read |
| **Preview** | the petition with this week's prayer list, and as it reads with no names (the Prayer Book) |
| **As EpiscoBulletin has it** | puts this place back |

Checks before saving: the wording has **N.** (or **N..** for "names and a
full stop", shown as a tick box "ends the sentence"), at least one group is
ticked, and the wording has no `{{`, `}}` or `|`.

**Save** applies to every service using that form that follows the prayer
list; a service whose list is already checked is rebuilt with its own
names. A service edited by hand asks first, as today.

## 2. Where the parish's wording is kept

**A wording file, not a copy of the form** (decided).
`prayer-wording.json` in the library folder, copied between computers like
`prayer-list.json`. For each form, each changed place: the place as
EpiscoBulletin had it (its groups, with-names and without-names text) and the
parish's version (groups, with-names text).

* The rest of the form stays EpiscoBulletin's, so corrections to the Prayer
  Book text in later versions still reach the parish.
* A place is matched by EpiscoBulletin's own place text and its position in
  the form. If a later version changes that place, the parish's version is
  not used and the Wording screen marks it *"EpiscoBulletin's text for this
  petition has changed: check your wording"*, showing both.
* The parish's own copies of a form (Library → Make a copy) are edited in
  the copy itself, so the screen works the same for them.


## 3. Parish-wide settings: how names are read

Parish details → Prayer list, a new part **How names are read**:

* **Bishops' titles**: *Douglas, our Bishop* (as now) · *Douglas our
  Bishop* · *our Bishop Douglas* (title first). Clergy and others always
  read name, then title (*Fr. Thomas, Rector*): "Rector Fr. Thomas" reads
  badly.
* **Several names**: *Mary, Robert, and David* (as now) · *Mary, Robert
  and David* (no comma before "and") · *Mary; Robert; David*.
* As now, names are joined with semicolons whenever one of them has a
  comma in it (*Justin, Archbishop of Canterbury; Michael, our Presiding
  Bishop; and Douglas, our Bishop*), else with commas (*Michael our
  Presiding Bishop, and Douglas our Bishop*).

Stored in `parish.json` with the other prayer-list settings
(`ListSettings`). The default is today's reading, so nothing changes until
a parish chooses.

## 4. Later

* **Make this a place for names**: select words in any petition on the
  Wording screen to add a place the Prayer Book doesn't have (e.g. a place
  for thanksgivings in Form V), with its with-names wording. Without names
  it adds nothing, like the places added to Forms III and IV.
* Wording for one service only (beyond editing the prayers by hand).

## Steps

1. **Core** (`crates/episco-core/src/names.rs`): `Wording` (the parish's
   places for a form) and `apply_wording(doc, &Wording) -> (doc, changed
   places)`; the name-reading settings in `join_names` and `read_as`.
   Tests: wording applied, a place that no longer matches left as
   EpiscoBulletin has it and reported, every setting with no names still the
   Prayer Book's words.
2. **App** (`src-tauri/src/prayer_list.rs`): load and save
   `prayer-wording.json` (added to `sync.rs`); weave with the wording;
   commands `prayer_wording_get(form)` (rows: petition, place, parish
   version, preview, *changed* mark) and `prayer_wording_set(form,
   places)`, which rebuilds the services using the form.
3. **Screen** (`ui/js/control/prayerwording.js`): the Wording screen and
   its links; the *How names are read* settings in Parish details.
4. **Docs**: `docs/bulletin.md`, the wiki's *Bulletin and Script* page,
   `docs/ewm-format.md` (the wording file).

## Decisions

| Question | Decision |
| --- | --- |
| Where the parish's wording is kept | **Its own file** (`prayer-wording.json`), not a copy of the form |
| The "without names" wording on this screen | **Never editable**; a parish copy of the form does that |
| Bishops' title styles | **All three offered**: *Douglas, our Bishop* (the default) · *Douglas our Bishop* · *our Bishop Douglas* |
| Adding places for names (*Make this a place for names*) | **Later**, not in the first version |

## As built

* The screen is **Wording of the names**, opened with **Wording…** in
  **Prayer list…** and in **Check the prayer list** (which **Names…** in
  Service settings opens). It isn't in the Library yet.
* **Whose names** is folded under each petition, listing the groups read
  there; open it for the tick boxes.
* The parish's own copies of a form are reworded in `prayer-wording.json`
  like the Prayer Book's forms (keyed by their `user:` id), not in the
  copy, so the screen works the same for every form.
* The examples use the parish list's names, or sample names (*Mary and
  Robert*, *Douglas*) for a group with none.
* Services follow the wording and the *How names are read* settings when
  they are opened, and the open service when either is saved; prayers
  edited by hand keep their text.
* Escape and Enter in a window opened over another (Wording… over the
  prayer list) act on the top one only.


## Changed: markers instead of the Wording screen

The Wording screen was found too complicated and was taken out, with
`prayer-wording.json`. A parish now edits a copy of the form, where the
places for names are markers in braces (`docs/ewm-format.md`, *Names in a
parish copy*):

* `{Bishops}`, `{Clergy}`, `{Leaders}`, `{City}`, `{Sick}`, `{Departed}`,
  `{Thanksgivings}`, `{Saints}`. `{Bishops}` reads the Archbishop, the
  Presiding Bishop and our Bishop together, whichever are listed.
* Words in square brackets with a marker are left out with no names; a
  marker alone reads *N.*
* **Make a copy** writes the form's places as markers; weaving reads them
  back as places (`names::places_to_markers` / `markers_to_places`).
* The Editor's **Insert name ▾** (in a copy of the Prayers of the People)
  puts a marker in.
* Form V's two places for bishops became one, so its copy has one
  `{Bishops}`; a stray `]` in its *live and work* petition was taken out.
* The *How names are read* settings (bishops' titles, joining names) stay.
