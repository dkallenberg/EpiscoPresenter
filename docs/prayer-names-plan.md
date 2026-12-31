# Plan: names in the Prayers of the People

Status: **built** (the places for names, the prayer list, weaving, the screens). What changed from the plan is noted below. Based on a friend's *Prayers of the People
Weaver* (a one-page web tool): EpiscoBulletin takes its idea of a parish prayer
list whose names are worked into the prayers, but keeps its own Prayer Book
texts. The Weaver's prayer texts, except Form III, are not the Prayer Book's
words, and its share link puts names in a web address and sends them to an
outside QR service. Neither is carried over.

## Decisions

| Question | Decision |
| --- | --- |
| Places for names in Forms III and IV (the Prayer Book has none) | **Yes**, "especially …" added where the parish customarily names people (BCP 383: "Adaptations or insertions suited to the occasion may be made") |
| How long a name stays on the list | **A Parish setup option:** never dropped (the default), or dropped after a set number of weeks. Each name shows how many weeks it has been on the list, and **To do** asks for the list to be checked for each service |
| Website bulletin and the names of the sick | **Printed by default.** A Parish setup option leaves them out |
| One list or one per service time | **One parish list by default.** A Parish setup option gives each regular service its own list |
| A place left blank | **The petition exactly as EpiscoBulletin's Prayer Book text has it:** nothing is added or removed |

## Where the names go

| Form | Places (Prayer Book) | Places added |
| --- | --- | --- |
| I (BCP 383) | our Bishop; our President; this city; a saint | the sick; the departed |
| II (BCP 385) | Bishop(s); the departed; prayers asked for (the sick); thanksgivings; a saint | — |
| III (BCP 387) | none | bishops and clergy; those in authority; the sick; the departed; thanksgivings |
| IV (BCP 388) | none | the Church's ministers; the nation; the sick; the departed |
| V (BCP 390) | Presiding Bishop; our Bishop(s); public office; this community; a saint | the sick; the departed |
| VI (BCP 392) | Presiding Bishop; our Bishop(s) | the sick; the departed |
| Rite I (BCP 328) | clergy; government; the sick and troubled; the departed; saints | — |

The places added are written into the texts as optional, so with no names
the petition is the Prayer Book's word for word.

## Blank places

A place with no names leaves its petition **exactly as the library text has
it**: the Prayer Book's *N.*, a bracketed "[especially *N.*]" and the rest
stay as they are, and an added place adds nothing. Only a place with names
changes its petition. Tests check every form with no names against the
current library text, character for character.

## Steps

### 1. Places for names in the `.ewm` format (`crates/episco-core`)

* An inline placeholder that keeps the Prayer Book wording it stands in for:
  `{{departed: [especially *N.*]}}`. With names, the whole placeholder
  becomes "especially James and Susan"; with none, it is the text after the
  colon, unchanged. An added place has nothing after the colon:
  `{{sick:}}`, with the words to put before the names given once in the
  place's definition ("especially").
* The parser reads it and the writer writes it back unchanged (round-trip
  tests). Anything without a placeholder reads as before.
* `weave(document, names) -> document`, and a name-joiner: "Mary",
  "Mary and Robert", "Mary, Robert, and David"; an entry such as "the
  Williams family" is kept whole.
* `docs/ewm-format.md`: the placeholder and the place names.

### 2. The built-in texts (`library/`)

* Each *N.* in Forms I–VI and the Rite I prayer becomes its placeholder,
  keeping its Prayer Book wording after the colon.
* The added places in the table above.
* Tests: every form with no names equals today's text; every form with all
  places filled reads correctly (one test per form).

### 3. The parish prayer list (`prayer-list.json` in the library folder)

* Copied between computers by the change log, like `parish.json`.
* Groups: Presiding Bishop; our Bishop(s); clergy (offered from Parish
  details → Staff & preachers); those in authority; this community; the
  sick and those in need; the departed; thanksgivings (birthdays,
  anniversaries); a saint or those remembered today.
* Each name records the date it was added and who added it. Wherever the
  list is shown or checked, each name shows how long it has been on:
  *new this week*, *2 weeks*, *6 weeks* (whole weeks from the date added to
  the service's date).
* **Keep again** on a name restarts its count from today (for someone still
  ill when the parish drops names automatically).
* **Import Weaver list…** (built, later taken out) read the Weaver's JSON export (`data.bishops`,
  `clergy`, `leaders`, `sick`, `departed`, `thanksgivings`), splitting the
  names at commas, semicolons and "and".

### 4. Parish setup options (`parish.json`, Parish details)

* **One prayer list for all services** (the default) or **a list for each
  regular service** (Parish details → Services). With separate lists, a
  service uses its regular service's list, else the first.
* **Names of the sick on the website bulletin**: printed (the default) or
  left out. When left out, the petition is printed with the place blank, so
  as the Prayer Book has it. The printed bulletin and the script always
  carry the names.

* **Names on the prayer list**: *kept until removed* (the default) or
  *dropped after N weeks* (a number of weeks, e.g. 4). Dropping is worked
  out from the service's date, so a service planned ahead leaves out a name
  that will have run its weeks by then; the name is taken off the list
  itself once that date has passed. It can be set for each group (e.g. the
  sick after 4 weeks, the departed after 1, the clergy never); a group
  without its own setting follows the parish's.

### 5. Each service (`src-tauri/src/services.rs`)

* The service keeps the names it uses in `service.toml` (`[prayer_names]`),
  copied from its prayer list when the service is made, and a
  `prayer_list_checked` mark.
* The prayers item is rebuilt from its form and the names when the service
  is made, when its form changes (`service_set_prayers`), and when its
  names change. The bulletin, script, Word files, slides, website bulletin
  and the presentation computer already read that item, so they need no
  change (the website bulletin gets the "leave out the sick" setting).
* If the prayers were edited by hand since they were last woven, the
  EpiscoBulletin asks before rebuilding them.
* The parish's own Prayers of the People (`user:` items) can use the same
  placeholders.

### 6. EpiscoBulletin screens (`ui/js/control/`)

* **Prayer list…** beside Parish details: the groups and names (one list,
  or a tab per regular service), **Import Weaver list…**.
* **Names** in the prayers' panel in the Editor: each place in this form
  with the names going there; changed for this service only, or **Use the
  prayer list** to take the list again. Blank places say "As in the Prayer
  Book".
* **To do**: *Check the prayer list* for every service until it is marked
  checked (the pop-up shows this service's names by place, with **Checked**
  to save). Checking it takes the latest list. Each name shows its weeks on
  the list; names past the parish's limit (or within a week of it) are
  marked, with **Remove** and **Keep again** beside them.

### 7. Documentation

`docs/bulletin.md`, the wiki's *Bulletin and Script* and *Planning Services*
pages, and the format spec.

## As built

* The placeholder is `{{groups:with names|without}}`: the words read with
  names (`N.` for them, `N..` for them and a full stop) and the Prayer
  Book's wording without (see `docs/ewm-format.md`).
* Form V also has places for the sick and the departed, so every form
  names both.
* Form I's "all the clergy" has no place (it read badly); its Bishop has.
* The setting for the places added to Forms III and IV was not needed: an
  empty place adds nothing, so with no names they read as the Prayer Book.
* The Prayer Book's text in a service still cannot be edited; reading names
  in is the one change it takes (`Service::set_woven_document`).
* The groups are in two parts. **Week to week**: the sick, the departed,
  thanksgivings (weeks on the list, dropping, checked each week).
  **Changes rarely**: Archbishop (added), Presiding Bishop, our Bishop(s),
  clergy, those in authority, each name with a title read after it, and
  the town or city (Forms I, V and VI: *For Riverton, for every city and
  community, …*) and saints remembered, both without a title. **Changes
  rarely** comes first on the screen, folded. These are never dropped, and every service follows the
  list for them, even once checked.
* Bishop and clergy places stand in for the Prayer Book's title, so it is
  never read twice. Form I: *For Justin, Archbishop of Canterbury; Michael,
  our Presiding Bishop; and Douglas, our Bishop, for Fr. Thomas, Rector;
  and Mtr. Sarah, Assistant Priest, and for all the clergy and people, let
  us pray to the Lord.*
