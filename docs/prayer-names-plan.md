# Plan: names in the Prayers of the People

Status: **planned, not started.** Based on a friend's *Prayers of the People
Weaver* (a one-page web tool): the Planner takes its idea of a parish prayer
list whose names are worked into the prayers, but keeps its own Prayer Book
texts. The Weaver's prayer texts, except Form III, are not the Prayer Book's
words, and its share link puts names in a web address and sends them to an
outside QR service. Neither is carried over.

## Decisions

| Question | Decision |
| --- | --- |
| Places for names in Forms III and IV (the Prayer Book has none) | **Yes**, "especially …" added where the parish customarily names people (BCP 383: "Adaptations or insertions suited to the occasion may be made") |
| How long a name stays on the list | **No expiry.** Names stay until someone removes them. **To do** asks for the list to be checked for each service |
| Website bulletin and the names of the sick | **Printed by default.** A Parish setup option leaves them out |
| One list or one per service time | **One parish list by default.** A Parish setup option gives each regular service its own list |
| A place left blank | **The petition exactly as the Planner's Prayer Book text has it:** nothing is added or removed |

## Where the names go

| Form | Places (Prayer Book) | Places added |
| --- | --- | --- |
| I (BCP 383) | our Bishop; our President; this city; a saint | the sick; the departed |
| II (BCP 385) | Bishop(s); the departed; prayers and thanksgivings asked for; a saint | — |
| III (BCP 387) | none | bishops and clergy; those in authority; the sick; the departed; thanksgivings |
| IV (BCP 388) | none | the Church's ministers; the nation; the sick; the departed |
| V (BCP 390) | Presiding Bishop; our Bishop(s); public office; this community; a saint | — |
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
* No expiry dates. Each name records who added it and when, so the list is
  easy to check.
* **Import Weaver list…** reads the Weaver's JSON export (`data.bishops`,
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
  Planner asks before rebuilding them.
* The parish's own Prayers of the People (`user:` items) can use the same
  placeholders.

### 6. Planner screens (`ui/js/control/`)

* **Prayer list…** beside Parish details: the groups and names (one list,
  or a tab per regular service), **Import Weaver list…**.
* **Names** in the prayers' panel in the Editor: each place in this form
  with the names going there; changed for this service only, or **Use the
  prayer list** to take the list again. Blank places say "As in the Prayer
  Book".
* **To do**: *Check the prayer list* for every service until it is marked
  checked (the pop-up shows this service's names by place, with **Checked**
  to save). Checking it takes the latest list.

### 7. Documentation

`docs/planner.md`, the wiki's *Bulletin and Script* and *Planning Services*
pages, and the format spec.
