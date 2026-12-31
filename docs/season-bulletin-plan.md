# Plan: a bulletin for the season, and a page for each week

Status: **proposed**, nothing built.

Some parishes print one bulletin for a whole season (all of Lent, say) with
the parts of the service that don't change, and hand out a page or small
booklet each week with the Collect, the readings and whatever else is that
week's. This plan has EpiscoBulletin make both.

## The idea

**Each Sunday stays a full service, as now.** Its slides, script and website
bulletin don't change. What is new is that its printed bulletin can be
divided in two:

| | **Season bulletin** | **Weekly page** |
| --- | --- | --- |
| Printed | once, for the season | every week |
| Made from | the season's order of service | that Sunday's service |
| Holds | what is the same every week | what is that week's |
| At the other's items | a line: *The First Reading — see this week's page* | nothing |
| Cover | *The Holy Eucharist · The Season of Lent 2027* | a heading: the day, date and time |
| Back page | the parish's, as now | none, unless chosen |

Nobody types anything twice: the hymns, preacher and reading texts are
filled in from **To do** once, as now, and go to the page, slides, script
and website together.

## What goes where

Every item is one or the other, chosen for you at first:

| On the weekly page | In the season bulletin |
| --- | --- |
| The Collect of the Day, readings, psalm and Gospel | The acclamation, Collect for Purity, Creed, Confession, Peace |
| Hymns and anthems, the prelude and postlude | The Prayers of the People (the form) |
| The preacher | The Great Thanksgiving, Lord's Prayer, Breaking of the Bread |
| | A sung Sanctus, and the postcommunion prayer, blessing and dismissal |

This is nearly the line the app already draws when a service is made from a
template: `is_proper` and `clear_weekly` (`src-tauri/src/services.rs`) say
what is new each week. The same rule should serve both.

The bar over a clicked item gets **Prints in: Season bulletin / Weekly
page**, for what a parish does otherwise (a Gloria setting sung all season,
a postcommunion prayer that changes). How it prints (Full text, Reference
line …) stays a separate choice.

The names in the Prayers of the People need care: the season bulletin always
has the form **without names**. The weekly page can list them under *We
pray for*, **off at first**, since the page goes home with people.

## Making them

1. **Services → New season bulletin…** Choose the season (its dates are
   filled in and can be changed), the regular service it is for (10:30, Rite
   II) and the template to start from.
2. The season's order opens like a template: arrange it, choose the
   Eucharistic Prayer and Prayers of the People, look it over in the
   Bulletin tab, and print it with the tools there now.
3. **Make the season's services** schedules every Sunday in it from that
   order, each with its propers.
4. Each week, **Weekly page** is a choice at the top of the Bulletin tab
   beside **Whole bulletin**. **To do** is as now.
5. **All the weekly pages…** saves the season's pages, or those ticked, in
   one PDF. Weeks with something left to do are listed first.

### The weekly page's paper

| Choice | |
| --- | --- |
| **One sheet, both sides** (at first) | 8½ × 11, flat, not folded |
| **Small booklet** | 8½ × 11 or larger, folded: 4 pages, or 8 for long readings |

It is fitted to whole sheets by the steps **Print pages** has now (closer
spacing, then smaller text, to 11 pt). If it still doesn't fit two sides, it
says so and offers the booklet; text is never cut off or made smaller
than that.

## When the two disagree

This is the real risk. The season bulletin is on paper in the pews; in week
three someone changes the Eucharistic Prayer, and the congregation is
reading the wrong words.

* **Mark as printed** keeps a copy of the season bulletin exactly as it was
  printed.
* Each service is then checked against that copy. A part that differs shows
  on **To do**: *The Eucharistic Prayer is not the one in the printed season
  bulletin*, with **Print it on this week's page** or **Go back to the
  season's**.
* An item added for one week (a baptism) goes on that week's page, with a
  line saying where it comes: *After the Sermon*.
* An item left out one week is noted there too: *The Creed is omitted
  today.*
* Changing the season's order after it is printed warns that the paper won't
  match.

## Days that don't fit a season bulletin

* **Ash Wednesday, Palm Sunday, Maundy Thursday, Good Friday and the
  Vigil** have orders of their own. They keep a whole bulletin, and are left
  out of the season unless ticked.
* **The Proper Preface** can change within a season: on ordinary Sundays
  after Pentecost and the Epiphany, and on feasts. If all the season's
  services use one, it is printed in its place. If not, the season bulletin
  has *The Proper Preface is said or sung* and the weekly page can print the
  words.
* **The Season after Pentecost** runs about six months, so the dates can
  be split: summer and autumn bulletins, for example.
* **Rite I at 8:00 and Rite II at 10:30** need a season bulletin each. Their
  weekly pages differ too (the Collect's wording, the hymns, the time).

## How it is built

| Part | Change |
| --- | --- |
| **The season** | A folder in `seasons/` in the parish library: `service.toml` and its texts, as a template has, with `season.json` (name, dates, regular service, the copy marked as printed). Kept apart from templates because it belongs to one year; next year's starts from a copy |
| **A service** | Two optional settings: which season it belongs to, and on an item, where it prints. By the rule at `PLAN_FORMAT` (`service.rs`), new optional settings need no new plan form: an older version opens the service, keeps them, and prints a whole bulletin |
| **The documents** | `bulletin()` in `crates/episco-core/src/bulletin.rs` divided by the choice above, with two new `DocKind`s, `Season` and `Week`. The preview (`to_html`) and Word file (`docx.rs`) then come mostly from what is there |
| **Paper** | A flat page: `Page::for_kind` (`docx.rs`), `pageSize` (`ui/js/print/sheets.js`), and `breaks.js`, where `folded()` always rounds up to 4 pages; a flat sheet needs 2. The PDF skips `booklet::impose` |
| **The check** | The printed copy's items compared with the service's, leaving out names and the Proper Preface, in episco-core with tests |
| **Screens** | The season card and dialog (`home.js`), **Weekly page** and **Prints in** (`bulletin.js`), the new lines in To do |
| **Sharing** | `seasons` added wherever `templates` is listed (`storage.rs`, `github.rs`), and the open-on-another-computer mark |

EpiscoPresenter needs no changes: it still receives whole services.

## In what order

1. **The weekly page.** The split, **Prints in**, the flat sheet, and the
   page from any service. Useful by itself: a parish can keep its
   season bulletin in Word and still get the weekly page from here.
2. **The season bulletin.** The season, its cover and *see this week's page*
   lines, and making its services.
3. **Mark as printed** and the check. Steps 2 and 3 go out in the same
   build, so nobody prints a season without the check.
4. **All the weekly pages** in one PDF.

Lent 2027 makes a good trial: the First to Fifth Sundays, February 14 to
March 14, with one Proper Preface to settle and few feasts in the way. The
trial is one season bulletin and five weekly pages, compared with what the
other parish printed.

## To ask the priest

1. **Could we have a copy of one season bulletin and two of its weekly
   pages?** This answers most of the rest.
2. Are the readings printed in full, or only cited?
3. Are the hymns on the weekly page as numbers, or with words or music?
4. What paper is each on, and is the weekly one folded?
5. Are announcements and the prayer list on it, or on a separate sheet?
6. What do they do when a week differs, as at a baptism?
7. How do they divide the Season after Pentecost?
8. Do they print the weekly pages one at a time, or the season's together?
9. Which translation do they print, and under what permission? Printing
   readings in full each week should be checked against the publisher's terms,
   and the page needs room for the notice.

## Decisions

| Question | Suggested |
| --- | --- |
| Weekly page's usual paper | One 8½ × 11 sheet, both sides |
| Hymns on the weekly page | As they print now: number and title, words or music if chosen |
| Names of the sick on the weekly page | Off at first |
| Announcements | Not in the first version: they are Google Slides here, with no text to print |
| Where to start | The weekly page (step 1), once the samples are in |
