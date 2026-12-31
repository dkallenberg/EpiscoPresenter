# Plan: Service settings in tabs

Status: **built**, with five tabs (see *Changed as built* at the end).

**⚙ Settings → Service settings…** (`openServiceSettings` in
`ui/js/control/looks.js`) is one long column of some two dozen settings, in
the order they were added. This plan sorts them into four tabs, like those
in Parish details. No setting is added, removed or saved differently in the
service's file.

## The tabs

| Tab | What is in it, in order |
| --- | --- |
| **Service** (opens first) | Title · Date, Season, Colour · A bishop presides · A deacon is serving |
| **Texts** | Rite, Readings track, Bible (and the note that they apply to texts added from now on) · Prayers of the People, with **Names…** (EpiscoBulletin only) · Eucharistic Prayer · Proper Preface · Add to this service (Baptism, Renewal, Confirmation) |
| **Music & bulletin** | Prelude and composer · Postlude and composer · Bulletin back page, with **Edit in Word** |
| **Screens** | Announcements deck, its check line, number of slides, **↻ Refresh slides** · Background set · Stream key colour and custom colour |

Music and the bulletin share a tab because the back page would be alone on
one of its own. If Paper or Service time later move here from the bulletin's
toolbar, **Bulletin** becomes a fifth tab.

The header image and cover stay out: they are changed from the bulletin's
header, where the result shows.

## How it behaves

* **One Save for all the tabs.** Changing tabs keeps what was typed, and
  Save and Cancel stay at the bottom with **Save order as template…**.
* **What happens at once.** Three things don't wait for Save today, and
  Cancel doesn't undo them: the back page choice, **Add** (Baptism …) and
  **↻ Refresh slides**. In tabs this is easier to miss, so the first two get
  a line saying *Changed at once; Undo puts it back.*
* **The box keeps one height**, that of the tallest tab, so the tabs and
  buttons don't jump. On a short window the pane scrolls, not the tabs.
* **It opens on Service**, or on the tab that a link asks for (below).
* **Keyboard**: the tabs are real tabs for a screen reader
  (`role="tablist"`), with the arrow keys moving between them.

## Links straight to a tab

`openServiceSettings(focus)` takes `"prelude"` or `"postlude"`, which nothing
passes any more. It becomes `openServiceSettings(tab = "service")`, and the
editor's *Change it in Service settings* link passes the tab it is about.
The messages and guides that name a setting add its tab, e.g. **Service
settings → Screens → Announcements deck**.

## Steps

1. **Share the tabs.** Take the tab switching out of `openParish`
   (`bulletin.js`) into a small helper in `util.js`,
   `tabbed([[key, label, node], …], start)`, and use it in Parish details.
   Nothing looks different yet, except that its tabs gain the keyboard and
   screen-reader handling.
2. **Sort the settings.** In `openServiceSettings`, put the existing rows in
   the four panes. The fields (`f`) and `save` stay as they are: a hidden
   pane's fields still hold their values.
3. **Links**: the `tab` argument and the editor's link.
4. **Words**: the "changed at once" lines; the paths in the wiki, `docs/`
   and the apps' own messages (about 25 mention Service settings; those
   that name a setting change).
5. **Check** in both apps, in day and night colours: change one setting on
   each tab, Save once, and see all four kept; Cancel keeps none; each
   setting of today's box is on exactly one tab.

Step 1 can go in by itself; steps 2 to 4 belong together. No Rust changes.

## Changed as built

* **Five tabs**: Service, Texts, **Music**, **Bulletin** and Screens.
* **The header image and cover are in the Bulletin tab too**, above the back
  page, as well as in the dialog opened from the bulletin's header. Both use
  `coverFields()` (`ui/js/control/cover.js`). In Service settings they wait
  for its Save.
* The back page still changes at once, and its tab says so.

## Since then

In EpiscoBulletin the settings are the **Service** tab beside the bulletin, in
sections that fold, each change kept at once; EpiscoPresenter, with no
bulletin, keeps the window. Both are made from the same controls
(`settingsFields` in `looks.js`), and the tabs are now **Day**, **Texts**,
**Music**, **Cover and back page** and **Slides and screens**.
