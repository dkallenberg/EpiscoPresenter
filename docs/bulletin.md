# EpiscoBulletin

EpiscoBulletin makes the parish's bulletins, and plans the services they are
made from. It was called EpiscoPlanner before 0.3.2. The names of the app and
its files changed, but the app's identity (`org.episcopresenter.planner`, with its
settings and library copy), its update files (`planner.json`) and the code's
`planner` mode keep the old word, so
installed copies update and keep their data. On Windows the first
EpiscoBulletin installer removes EpiscoPlanner
(`src-tauri/bulletin/installer-hooks.nsh`; the `.msi` keeps EpiscoPlanner's
upgrade code). On a Mac an update keeps the file name, so the app renames
itself the first time it opens (`src-tauri/src/rename.rs`).

The rector, administrator, musician and
technician plan services on their own computers (Mac or Windows) while the
presentation computer runs them. It is built from the same code as the
presentation app, so it has the same Services screen, timeline, editor,
library, propers, templates and slide layouts, but no output screens, live
controls or network sync. Its main work is the **bulletin** and the
**officiant's script** (the large tabs at the left); the slides are a tab away.

The cue sheet on the left is the order of service: the items, their type,
and the unsaved-changes dot. The slide planning (background thumbnails,
slide counts, the pre-service deck loop) is left to the presentation app.

## The parish library folder

On first run EpiscoBulletin asks for the **parish library folder** and **your
name** (shown to the others as who changed what). Use a folder everyone can
reach, for example a shared Google Drive folder synced to each computer with
Google Drive for desktop. Everything is kept there:

```text
Parish Library/
  services/     one folder per service (service.toml + its texts)
  templates/    service order templates
  library/      saved items and imported hymns
  media/        pictures and videos
  backgrounds/  slide backgrounds
  bible/        the parish's Bible text files (NRSVue.json, NRSV.json)
  bulletins/    exported bulletins and scripts
  layouts.json  slide layouts (Layout tool)
  parish.json   parish details for bulletins
```

**Google Drive without Drive for desktop.** The apps can also reach the
shared folder in Google Drive themselves: each person signs in with their
Google account and picks the folder, and the app keeps a full copy of it on
the computer. See [google-drive.md](google-drive.md) for the one-time Google
setup and the steps on each computer.

**GitHub instead of a shared folder (trial).** The library can also be kept
in a private GitHub repository: each save goes up as one piece and arrives
on the other computers whole, and every version is kept. See
[github.md](github.md).

An empty folder is set up the first time it is chosen. Change the folder or
your name at any time in **⚙ Settings → Parish library folder…** (the gear
at the right end of the top bar); **This computer only** keeps everything in
the app's own folder instead. If the shared folder cannot be found (for
example Google Drive is not running), the gear and that menu item turn gold
and EpiscoBulletin works from this computer's folder until it is back.

On the presentation computer, set the shared folder to **Available offline**
in Google Drive, so services are on the computer before Sunday.

**Each computer's own copy.** Both apps keep a copy of the parish library
on the computer (library items and hymns, media, backgrounds, the Bible
file, slide layouts and parish details) and work from it, so the Library
opens quickly and keeps working when Google Drive is not. The shared folder
holds a **change log** for each computer (`change-log/<computer>.jsonl`):
a line for every file it added, changed or removed. At start-up, every
15 seconds, and a couple of seconds after anything in the library is saved,
each app reads what the other computers have logged since it
last looked and copies just those files (or removes them), then sends its
own changes to the shared folder and logs them. A file whose log line
arrives before the file itself (Google Drive can be slow) waits until it is
there. The first time, or with a new shared folder, the copy and the shared
folder are compared file by file instead: a file on one side only goes to
the other, and where both have it the newer wins (nothing is removed).
Google Drive's conflict copies (`name (1).ewm` beside `name.ewm`, made when
two computers change a file at once) are left out.

With the library in a **GitHub repository** there is no change log: the
repository's copy on the computer takes each commit whole, so the app
compares it with its own copy directly, both ways, every 15 seconds and
soon after a save. A file changed on one side only goes to the other, and a
file removed on one side is removed on the other, so edits and removals made
on github.com reach every computer too. A file changed on both at once: this
computer's goes up and the other is kept in the repository copy's
`.conflicts` folder. (The `change-log` folder in a repository is no longer
used; once every computer has the new version it can be deleted.)

The Library shows how the copy stands under its list: **✓ In step with the
other computers** and when it last checked, **⇣ changes still downloading**
while Google Drive brings another computer's files, or **⚠** and why when
the shared folder cannot be reached.

**Copies of the same item.** An item in the library more than once (the
same hymn number, or the same kind and title) is marked **×2** in the list.
Select it to see the others and click **Keep this one** to remove the rest:
services keep their own words, so nothing else changes.
Until EpiscoBulletin's first copy is made it works from the shared folder.
Services and templates are not copied: they stay in the shared folder
(EpiscoPresenter takes its own copy of a service when it is Ready). The
copy is in the app's local data folder (on macOS
`~/Library/Application Support/org.episcopresenter.planner/parish-library/`;
EpiscoPresenter's is its own data folder).

**Speed.** Google Drive for desktop normally *streams* files: it downloads a
file's contents the first time it is read, which makes a folder of many
small files slow to open. On every computer that uses the shared folder,
right-click the folder in Finder (or Explorer) and choose **Google Drive →
Available offline** (or set Drive to *Mirror files* in its preferences), so
the files are already on the computer. The apps also remember the list of
services, templates and library items on each computer (in the app's cache
folder, never in the shared folder) and read a file again only when its
date or size has changed, so after the first start the Services screen and
the Library open without reading the files' contents.

The choice is kept per computer in `library.json` in the app's settings
folder (on macOS `~/Library/Application Support/org.episcopresenter.planner/`).

## Bulletin and script

EpiscoBulletin opens on the **Bulletin** tab, and so does every service
opened or made. **Script** and **Website** are beside it; the **Editor**,
**Library** and **Slides** are at the right. **Edit item…**, in the bar over
the selected item, opens it in the Editor. The
**Bulletin** is a live preview of the printed
bulletin in Garamond, updated as the service changes. The bar above it has
the **Service time**, the **Paper** (**11 × 17, folded** into 8½ × 11 pages,
the default; 8½ × 14 (legal), folded into 7 × 8½ pages; or 8½ × 11, folded
into 5½ × 8½ pages; also in Parish details),
**B** / **I**, **Reading texts…**, **Parish details…**, and a **⤓ ▾** download menu: **Word document (.docx)** and **PDF for printing** (a booklet, made with Word or LibreOffice), and **Print pages (trial)**: the bulletin on its real pages in a window of its own (`ui/print.html`, `ui/js/print/`), with a booklet PDF made of those pages by the app's own web view (`src-tauri/src/print.rs`), or a Word file laid out the same (`docx.rs`, `to_docx_fitted`). With a choice under **Fit to pages…**, the Word document and the PDF are those pages.

**To do**, beside the page, lists what the service still needs: the
parish's name and details, the service time, the announcements' Google
Slides link, a reading's text, a hymn not yet chosen, the psalm's music
(unless it is said), the preacher, an anthem, the prelude and postlude, and
a Eucharistic Prayer with its names not filled in (Prayer B's "[N. and]";
Prayer D's "(NN. and)", "[Remember N.]" and "(with N.)"), which opens in the
Editor.
Each line opens a small window in the middle with just what it needs
(ui/js/control/todo.js); Save fills it in and closes. A hymn is found in
the Library by number or title, with its verses sung, or added new in the
Editor; a psalm gets its antiphon and setting, or is marked said
responsively (`psalm_said: true`); anthems, preludes and postludes from
earlier services are offered as their titles are typed. "Nothing left to
do ✓" when it is ready.

* **Click an item** in the preview (or the service list) and choose how it
  appears in the bar that appears just above it:
  * **Reference line**: title, opening words and the page or hymn number,
    e.g. *Collect for Purity — Almighty God, to you all hearts are open… BCP 355*.
  * **Full text**: every word, speaker labels, the people's parts in bold.
  * **Responses only**: the title and just what the people say, each with
    the line that cues it (*The Word of the Lord. / Thanks be to God.*);
    of a long one, only its end, so the people know when to answer (*. . .
    Therefore we proclaim the mystery of faith: / Christ has died.*). A
    litany's response, said after every petition, is printed once, after
    *At the end of each petition.*, with the words every petition ends in
    (*. . . let us pray to the Lord. / Lord, have mercy.*). Where the people
    have no words (Prayers of the People, Form II), the rubrics telling them
    what to do are printed.
  * **Title only**, or **Left out**.

  The usual choice for each item is underlined: Prayer Book texts (a `BCP`
  citation) as reference lines, hymns and anthems as title and number, the
  sermon and announcements as titles, the readings, psalm, collect and
  prayers in full, pictures and planned blanks left out. Choosing the usual
  one again clears your choice. The choice is saved in the service plan
  (`bulletin = "full"` on the cue).
* **Readings on the slides** show just the title and the responses (*The
  Word of the Lord. / Thanks be to God.*); the congregation reads along in
  the bulletin, which prints the text in full. To project the text too,
  tick **Show the reading on the slides** in the reading's panel in the
  Editor.
* **Reading texts…**: the app does not include scripture (the NRSV and
  NRSVue are copyright the National Council of Churches), so readings get
  their text in one of two ways:
  * **A Bible file.** If the parish has the translation as a JSON file
    (books → chapters → verses), click **Import Bible file…** once. It is
    checked and copied into the library folder (`bible/NRSVue.json`), so
    every computer has it. From then on every reading fills in from its
    citation by itself: when the propers are added from the lectionary,
    and when a service is created. **Fill missing readings** does it for a
    service that already exists, and **Refill** redoes one reading.
    Citations are read as the lectionary writes them: ranges and lists
    (*Isaiah 61:1-4, 8-11*), across chapters (*Genesis 1:1—2:4a*), optional
    verses in brackets (included), one-chapter books (*Philemon 1-21*),
    the first of several choices (*Acts 2:1-21 (or Ezekiel 37:1-14)*), and
    part-verses (*27a*, *9b*), which are cut at the clause nearest the
    middle of the verse, so check those by eye. Every reading in the
    lectionary (808 citations) has been checked against an NRSVue file.
  * **Paste.** Without a Bible file, **Open ↗** shows the passage in your
    browser (Bible Gateway for the NRSVue, Oremus for the NRSV); copy it,
    paste it and click **Use pasted**. Headings, footnotes and the
    copyright line are removed; verse numbers are kept for the slides only.

  Either way the text appears in the bulletin (in its paragraphs), the
  script and on the slides (about 40 words each). Until then a reading in full text shows a yellow
  *[The text of … goes here]*, also highlighted in the Word file, and the
  button turns gold and counts the readings still to add. Clicking a
  placeholder opens the dialog at that reading.

  Keep the Bible file in the parish library folder only: do not share it
  beyond what the parish's use of the translation allows.
* **Service time** goes on the cover: *November 9, 2025 at 8 o'clock in the
  morning*. The cover also names the Sunday from the date.
* **The header's words** (the title, the day, the date and time, the text
  above the picture and its caption) are typed into on the page, like the items, for this
  service only (`bulletin_set_cover_line`). They are kept in the plan as
  `liturgy`, `cover_day`, `cover_when` and `cover_caption`; cleared, a line
  goes back to its usual words. Changing the service's date drops a typed day
  and date, and changing its time a typed date; a copy or a template starts
  without them.
* **Speaker labels** (*People*, *All*, *Celebrant*…) print once at the
  start of each block by the same speaker, in the bulletin and the script:
  the Creed's paragraphs share one *All*, and a rubric in the middle does
  not repeat the label. **Parish details…** can switch this to every
  paragraph.
* **Prayers split across slides** print as one paragraph: when the same
  speaker carries on after a slide break, the bulletin and script run the
  text on (the slides keep their own breaks).
* **The prelude**: the first row of the service list, **♪ Prelude**, and
  the first line of the bulletin (*Add the title and composer* until it is
  filled in; that reminder is not printed). Click either for its title and
  composer (with any arranger: *Johann Sebastian Bach, arr. by Homer
  Whitfield*); they are also in **⚙ Settings → Service settings → Music**. It heads
  the bulletin and script (*Prelude — Adagio — Johann Sebastian Bach…*) and
  shows on the live stream's welcome before the service.
* **The postlude**: the last row of the service list, **♪ Postlude**, and
  the last line of the bulletin and script, set the same way (and in
  Service settings). It is not on the live stream.
* **Shortening or leaving them out**: the Prelude and Postlude boxes have
  **In the bulletin**: *Title and composer* (the usual), *Name only* (just
  "Prelude", e.g. when the piece is not chosen) or *Left out*. A piece left
  out keeps a faint line in the Bulletin tab (not printed) to bring it back,
  the service list says so, and the script still names it. Until a piece
  the bulletin shows is named, To do lists *Name the prelude* or *Name the
  postlude*.
* **Choir anthems**: **+ Add → Choir anthem…** asks for its name in the
  service (*Offertory Anthem* to start with), its title and composer. The
  bulletin lists it like a hymn (*Offertory Anthem — Ave verum corpus — W.
  A. Mozart*), and on the live stream it is a lower third with the name
  above and the title and composer in the bar. Change the title and
  composer in the Editor (**Anthem title**, **Composer**); until it has
  them, To do says *Name the anthem*.
* **The sermon**: in the Editor, the sermon item has the preacher's title
  (*The Rev.*, *The Very Rev.*, *The Rt. Rev.* … or your own), name and
  position. **Preacher** offers the parish's preachers from Parish details →
  **Staff & preachers** (or someone else); the bulletin prints *The Sermon — The Very Rev.
  Jane Doe, Rector*, and the slide shows the same.
* **Regular services**: Parish details → **Services** holds the parish's
  regular services, each with its day, time, rite, music places and bulletin
  paper (see [services.md](services.md#regular-services)). Schedule services
  offers them for one service and makes each one that is ticked for the
  weeks ahead; every service card shows its time. The Bulletin tab's
  **Paper** is this service's (the parish's is the usual one).
* **Header image and cover** (point at the header in the Bulletin tab, then
  **Edit header image and cover…**, or **⚙ Settings → Service settings →
  Cover and back page**; `ui/js/control/cover.js`): the logo above the title, beside it (as tall
  as the title, day and date, centred beside it), or a title page (the first
  page to itself; the service starts on the next): **picture at the left**,
  the page's full height, the titles centred beside it, or **picture
  above** the titles, **Picture size** Small, Medium (at first) or Large. Any of
  them can have a **Caption** in italics under the picture (`cover_caption`)
  and **text above the picture** across the top (`cover_above`), typed on the
  page at **+ Add a caption** and **+ Add text above the picture** (not
  printed) or in that window. The script has neither. Saved in
  the plan as `cover_layout` (and `cover_size`) when it is not the parish's
  usual way (Parish details). **Choose…** opens the media
  chooser filtered to #CoverArt (Import… there tags new pictures #CoverArt)
  and puts the chosen PNG or JPEG in place of the logo (`cover_image` in
  the plan, copied into the library's `media` folder if it is outside it).
* **Day and night**: **⚙ Settings → Day colours / Night colours** switches EpiscoBulletin's colours
  (at first it follows the computer's setting). EpiscoPresenter is always
  dark.
* **Parish details…**: its **Parish** tab has the name, place, address,
  phone, website, email and logo (PNG or JPEG); its **Bulletin** tab the
  cover title, cover logo, paper, speaker labels, the back page from a Word
  file, the welcome for visitors and the music licence notice. A service
  can use its own Word back page, or none, in **Service settings → Cover and back page**, under
  **Bulletin back page** (with **Edit in Word**). Its **Services** tab holds the regular services. Its **Staff & preachers** tab lists the
  clergy, staff and regular preachers (title, name, position), each with a
  **Preaches** tick for those offered as a sermon's preacher; an older
  parish file's Rector, Assistant and Bishop are carried into it. They print on the cover and back page and are kept in
  `parish.json` in the library folder, so everyone shares them (a logo from
  elsewhere is copied in as `parish-logo.png`).
* **Export bulletin to Word** saves a `.docx` (suggested in the library's
  `bulletins/` folder, named like `2025-11-09 0800 Bulletin.docx`) and opens
  it. It is set up for **book fold**: Word shows the folded pages and, on
  a two-sided printer, prints them in booklet order on 11 × 17, legal or
  letter paper to fold in half. The service starts on the first page,
  under the title, in Garamond 12 pt (or the font chosen in the Bulletin tab or
  Parish details, which goes inside the file) with 0.5 in margins. (LibreOffice and Google Docs ignore book fold and show the
  pages as landscape sheets.) Edit the Word file freely for last touches.

**Edit the text in place**, like a word processor, in both the Bulletin
and the Script: click into any line and type. **Enter** starts a new line
(an empty line puts space between paragraphs, on the page but not the slides),
**Backspace** at the start of a line joins it to the one before,
**Ctrl/⌘ B** and **Ctrl/⌘ I** (or the **B** and **I** buttons) make bold
and italic, and **Esc** undoes the changes to the line you are in. Click an
item's title to rename it. Changes are saved as you go, into the item
itself, so the slides change with them. Text the app makes up (opening
words, page numbers, the cover's date) changes with the service, the
parish details or the item's style instead.

The **Script** tab is the officiant's copy: every word of every item, the
rubrics in red, large type on letter paper, the Great Thanksgiving starting
a new page. **Export script to Word** works the same way.

A **hymn** in the script has the same choices as in the bulletin: click it
and choose **Reference line**, **Full text**, **Responses only**, **Title
only** or **Left out** in the bar above it. The usual is the full text (or
its line, while it has no words or picture yet). A hymn with a **Picture of
the hymn** (in the Editor's **Hymn words**) prints the picture in place of
its words, in the script and in the bulletin (Full text). The choice is
saved in the service plan (`script = "reference"` on the cue).

**Music that includes its words** (an acclamation, a sung Sanctus): the
bulletin and the script print the picture of the music and not the words
again; the sanctuary shows the words, the stream both. See
[Library: music with its words](library.md#music-with-its-words).

**Music longer than the page**: a PNG or JPEG picture with several lines of
music can go on over a page, so it leaves no large gap at the foot of the one
before. The app finds the blank paper between the lines (`musiclines.rs`),
keeping each line's words, and staves joined by a barline or brace, together.
The picture's file is not changed. One it cannot be sure of (a crooked scan,
chant on four lines) stays whole, as do all pictures on the website.

The preview and the Word files are built from one description of the
document (`episco-core`'s `bulletin` module, written out by its `docx`
module), so they always match.

### Names in the Prayers of the People

The **prayer list** holds the names read in the Prayers of the People:
**Prayer list…** in the bar above the page. It has two parts:

* **Changes rarely** (first, folded; its heading lists the names in it):
  *Archbishop*, *Our Presiding Bishop*, *Our
  Bishop(s)*, *Clergy* and *Those in authority*, each name with a title
  read after it (*Fr. Thomas, Rector*; a bishop with none is *our
  Bishop*), and *Our town or city* (*Riverton*), read in Form I (*For
  Riverton, for every city and community, …*, for "this city (town,
  village, *N.*)"), Form V (*all who live and work in Riverton*) and
  Form VI (*For Riverton, the nation, and the world*), and *Saints
  remembered* (*In the communion of Thomas and of all the saints*). In Form I: *For Justin, Archbishop of Canterbury;
  Michael, our Presiding Bishop; and Douglas, our Bishop, for Fr. Thomas,
  Rector; and Mtr. Sarah, Assistant Priest, and for all the clergy and
  people, let us pray to the Lord.* These are never dropped, and every
  service reads them as the list has them.
* **Week to week**: *The sick and those in need*, *The departed* and
  *Thanksgivings*. Each name shows how long it has been on the list
  (*new this week*, *5 weeks*); **Keep again** starts its weeks again from
  today.

The list is `prayer-list.json` in the library folder, copied between
computers like the parish details.

* **A service follows the list until it is checked** (`[prayer_names]`
  in `service.toml`): it takes the list's names when it is made, when it
  is opened, and when the list is saved while it is open, and has them
  read into its Prayers of the People. Once the list is checked for it
  (To do), it keeps its own names. Changing the form keeps them.
* **A box left blank keeps the Prayer Book's words**, exactly as they are
  (*N.*, *[especially N.]* and all). Only a place with names changes.
* **Where the names go**: the Prayer Book's own places for names in
  Forms I–VI and the Rite I prayer, and places for the sick and the
  departed where it has none (and the Church, the nation and thanksgivings
  in Forms III and IV), as BCP 383 allows ("Adaptations or insertions
  suited to the occasion may be made"). The places are written into the
  texts ([ewm-format.md](ewm-format.md#places-for-names)), so a parish's
  own Prayers of the People can have them too.
* **To do** lists **Check the prayer list** until it is checked for the
  service: this week's names (the four weekly groups), one to a line, beside its petition and the
  list's names with their weeks (a name in its last week is marked).
  **Use the prayer list** takes the list's names as they are now;
  **Checked ✓** saves. **⚙ Settings → Service settings → Texts → Names…** opens the
  same window.
* **Parish details → Prayer list**: one list for every service (the
  usual) or a list for each regular service; the weekly names kept until
  taken off (the usual) or dropped after a number of weeks, with a rule of
  its own for any of the four (the sick after 4 weeks); and whether to
  leave the names of the sick off the website bulletin (the printed
  bulletin and the script keep them).
* **The words around the names**: make a copy of the form in the
  Library and edit it. In a copy of the Prayers of the People the
  Editor's **Insert name ▾** puts in a marker where names are read:
  `{Bishops}` (the Archbishop, Presiding Bishop and our Bishop together,
  whichever are listed), `{Clergy}`, `{Leaders}`, `{City}`, `{Sick}`,
  `{Departed}`, `{Thanksgivings}`, `{Saints}`. Words in square brackets
  with a marker are left out when there are no names: `[, especially
  {Sick}]`. A marker with no names reads *N.*
  ([ewm-format.md](ewm-format.md#names-in-a-parish-copy)).
* **Parish details → Prayer list → How names are read**: bishops' titles
  *Douglas, our Bishop* (the usual), *Douglas our Bishop* or *our Bishop
  Douglas* (clergy and others are always *Fr. Thomas, Rector*); several
  names *Mary, Robert, and David* (the usual), *Mary, Robert and David* or
  *Mary; Robert; David*. Names with a comma in them are always kept apart
  with semicolons.
* The Prayer Book's text still cannot be edited in a service; a parish
  version can. One edited by hand is not changed when the names change
  unless you say so.

### The website bulletin

The **Website** tab is the bulletin for the parish website (a Squarespace
Code Block). Each item has its own **On the website:** choice (`web = "…"`
on the cue in `service.toml`); with none it follows the printed bulletin.
**Copy for Squarespace** copies one piece of HTML: its styles scoped under
`.episco-bulletin`, plain `div`s (so the site's theme does not restyle
it), pictures inside it as `data:` URLs (scaled to at most 1400 pixels
wide, the logo 440 and only on the cover, then saved as PNG or JPEG,
whichever is smaller; `webimage.rs`), and nothing of the preview (no
editing marks, no gaps for readings still to be added). It is one column,
with speaker labels above the words on a phone. See the wiki's *Bulletin
and script* page for the steps in Squarespace.

## Ready for Sunday: sending services to the presentation computer

EpiscoPresenter never works from the shared folder. In EpiscoBulletin's
Services screen, **Mark Ready** on a service when it is ready to go to the
presentation computer (the button turns green: *✓ Ready*).

First the service is checked for files that can't be found, or that are only
on this computer (outside the parish library): its backgrounds, pictures,
videos, music images and PDFs, and the bulletin's cover and back page. Any
are listed with the items that use them, to put right or to **Mark Ready
anyway**. The check reads only; it runs when the button is clicked, not after
later changes. The list is made in `crates/episco-core/src/package.rs`, and is
also what goes into a service file (below). Layouts, background sets chosen by
colour or season, and parish details are not in it yet.

On the presentation computer:

1. In EpiscoPresenter, open **⚙ Settings → Parish library folder…** once and choose the same parish
   library folder (set it to *Available offline* in Google Drive).
2. Within a minute the service is copied to that computer, with its texts,
   the pictures and videos it uses, and the slide layouts. It is listed in
   the Services screen's usual list, its card marked *✓ On this computer*,
   and runs from that copy.
3. Changes made in EpiscoBulletin afterwards are copied over automatically,
   unless the service is open on the presentation computer or was changed
   there. Then it shows **Updated in EpiscoBulletin** (or **Changed in both**),
   and **⟳ Updated in EpiscoBulletin** appears in the top bar while it is open:
   click it (or **Refresh**) when it is safe to take EpiscoBulletin's version.
   Any file added, removed or changed counts, even one that reaches the
   shared folder late with the earlier date it was saved on.
4. A service whose plan names texts that have not reached the shared folder
   yet shows **⇣ Still arriving** and is not copied until they have: a
   service missing a text would not open, so the presentation computer
   keeps the copy it has.
5. A service for this weekend (today to the coming Sunday) that was *not*
   marked Ready is listed too, with **⚠ Not marked Ready** and **Download**,
   in case someone forgot. It is copied only when **Download** is clicked,
   and later changes are not copied by themselves (use **Refresh**).

A Drive outage, a sync conflict or a late edit in EpiscoBulletin cannot change
what is on the screens during a service. Taking a service back (click
*✓ Ready* again) stops further updates; the copy already on the presentation
computer stays.

## A service as one file

**Save file…** on a service in the Services screen (either app) saves it as one
`.episcoservice` file: for a USB stick when the internet or Google Drive is
down, or as a backup. **Open file…** at the top of the screen opens one.

* **In it:** the service's texts, the pictures, videos and music its slides
  use, and the Google Slides decks as this computer last downloaded them. The
  names on the prayer list are in the texts, so look after the stick.
* **Not in it:** files only the printed bulletin uses (the cover picture, the
  back page, a hymn's printed music), slide layouts, background sets and parish
  details: the computer it is opened on uses its own. Anything else that has to
  be left out is listed before it is saved.
* **Checked:** the file is read back after it is saved, and every file in it is
  compared with its fingerprint before anything is opened. One that is damaged
  or half copied is refused, and nothing here changes.
* **A service of the same name** that differs is replaced, or both are kept, as
  you choose. One that is open can't be replaced. In EpiscoBulletin a replaced
  service must be marked Ready again.
* **A picture of the same name** that differs from the library's is added
  beside it under another name, for this service only.
* On the presentation computer, a service opened from a file is never replaced
  by itself: if the parish library has another version it shows **Changed in
  both**, and **Refresh** takes EpiscoBulletin's.

The form of the file is described in `crates/episco-core/src/packfile.rs`;
saving and opening are in `src-tauri/src/package.rs`.

## Running and installing

* Development: `cargo bulletin`.
* Installer: `cargo tauri build --config src-tauri/bulletin/bundle.json`
  (builds "EpiscoBulletin" with its own app identity, so it installs beside
  the presentation app).

## Open on another computer

When a planner opens a service (or a template) from the shared folder, the
app marks it as open, with the name set with the library folder, in the
shared folder's `in-use/` folder (one small file per service, kept apart
from the service so the presentation computer does not see a change). The
mark is confirmed every 20 seconds and removed on closing; one not
confirmed for 3 minutes (a computer that crashed or went to sleep) no
longer counts.

* The **Services** screen shows **Open on Rector's computer** on a service
  someone else has open.
* Opening it gives **view only**: everything can be read, nothing can be
  changed (and nothing is saved). The top bar says **Open on Rector's
  computer · Take over**.
* **Take over** reloads the service as last saved and makes it yours. On
  the other computer it turns view only within about 20 seconds (plus
  however long Google Drive takes), with a note of who took it over; what
  they changed before that is saved.

## Coming next

1. Working together safely: live refresh when someone else saves, and a
   side-by-side choice instead of conflict copies.
2. Bulletin styles per item type (Prelude, Anthem with composer, Homily
   with preacher, one-line instructions) and the two psalm styles.
3. A Sunday with two services (8:00 Rite I, 10:30 Rite II) sharing propers.
4. The web bulletin.
5. ~~The presentation app reading services from the shared folder~~: done
   (Ready for Sunday, above).
