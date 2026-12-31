# Operator guide

The control window has three panes: the **service timeline** (left), the
**slides / editor** (center) and the **live previews and stage controls** (right).

## Top bar

| Shows | Does |
| --- | --- |
| ☰ Services | The Services screen: upcoming services, **Schedule services…** (one service, or the regular services), Open file…, Example. It also opens when the app starts. See [services.md](services.md). |
| The service | Its title, date and time. |
| Save state | **Saved ✓** or **Saving…**, since services save themselves. For the example (or a copy), **Not saved yet · Keep this service** adds it to your services. |
| 🖥 and 📡 (screen icons, right end) | One icon for each screen this computer drives: the monitor for the sanctuary screen and the broadcast icon for the live stream (one computer shows both; with two computers, each shows its own). **Red** while that screen is closed, **green** while it is open; hover for where it is. Click for the **Output screens** card: open, close or move them. (EpiscoPresenter only.) |
| ⚙ (gear icon, right end) | Settings: everything not needed every week, in one menu (below). |

**⚙ Settings** (the gear at the right end of the top bar):

| Group | Entry | Does |
| --- | --- | --- |
| This service | Service settings… | In EpiscoBulletin, the **Service** tab beside the bulletin, where each change is kept at once; in EpiscoPresenter, a window in tabs, with one Save. **Day**: title, date, season, colour, bishop, deacon. **Texts**: rite (I or II), lectionary track, Bible version for reading texts, the Prayers of the People, Eucharistic Prayer and Proper Preface, adding a baptism or confirmation. **Music**: prelude and postlude. **Cover and back page**: header image and cover, back page. **Slides and screens**: the announcements deck (Google Slides link and its number of slides), background set and stream key colour. |
| | Save a copy… | Writes a copy of the service elsewhere. |
| Screens | Output screens… | Opens the output screens, which do not open by themselves: for the Sanctuary (and Live Stream), **Full screen** on a monitor (the second monitor unless you choose another), **Window** for an ordinary window, or **Close**. It shows how many are open. In an output, Esc leaves full screen; a double-click toggles it. On the Mac a full-screen output is on every desktop (Space) of its monitor and above other windows, so switching desktops (a swipe, Mission Control, Ctrl-arrow) leaves it showing. |
| | Slide layouts… | Where text, titles and music go on each kind of slide, their fonts, and how much text a slide holds. See [layouts.md](layouts.md). |
| | Connection to the other computer… | The sanctuary and live-stream computers (below). |
| Parish | Parish library folder… | The shared parish library folder. Marked ⚠ (and the ⚙ button too) when it cannot be found. |
| | Parish details… | (EpiscoBulletin) Name, regular services, staff and preachers, and bulletin options. |
| This computer | Day / Night colours | (EpiscoBulletin) Light or dark screens. |

The **status pill** at the right end (EpiscoPresenter) shows the connection
in plain words: **One computer**, **Live stream connected ✓** / **Waiting
for the live-stream computer** (on the sanctuary computer), or **Following …
✓** / **Not connected to the sanctuary computer** (on the live-stream
computer), and the tablets connected (**· 1 tablet**). Its dot is green when
all is well; the pill turns gold when the connection is lost or the parish
library folder cannot be found (**· ⚠ Library folder**). Click it for the
details (the address and delay, the tablets by name, the library folder)
and a button to each setting: **Connection to the other computer…**,
**Tablet remote…**, **Parish library folder…** and **Updates…**. A stage
message, when one is active, is shown beside it on every computer.

## Getting started

Until it is done (or hidden), the Services screen shows **Getting started**:
choose the parish library folder, then in EpiscoPresenter choose the screens
and, if there are two computers, connect them (or **One computer is
enough**); in EpiscoBulletin add the parish's details and plan the coming
Sundays. Each step has a **Do it…** button and is ticked when done.

When something goes wrong, the message says what to try next (for example,
"Check that the folder can be reached (is Google Drive running?)"), with the
technical detail at the end for whoever helps.

## Service timeline (left)

* The first row is **Before the service**: the announcements loop that runs
  until the first item is shown. It is marked **On screen** while it runs.
* Each row shows the item's number, a small picture of its slides (the
  sanctuary's background with the live stream's inset; the announcements
  deck's slide; EpiscoPresenter only), an icon for its kind and its name, with
  **On screen 2/5** (which slide) while it is shown and **●** while it has
  unsaved changes. Hover a row for the rest: its kind and number of slides,
  its caption, and its backgrounds on both screens.
* **Click** selects a cue (for the editor and slide grid), **double-click** puts
  it on air, **drag** a row up or down to reorder (a gold line shows where it will go). Hover a row for ↑ ↓ ✕.
* **+ Add** inserts after the selected cue. It opens on what most weeks
  need: **From library…**, **Propers…**, **Choir anthem…**, **Blank
  (sanctuary only)** and **New slides (slide maker)**. **More… ▸** shows the
  rest: slides from a PDF, a Google Slides presentation, a web video,
  existing `.ewm` files (several at once), and a new empty item of each
  kind. See [library.md](library.md).
* **≡** beside **+ Add** makes the list **compact**: one short line for each
  item, without the pictures, so a whole service fits. Click it again for
  the full rows. Each computer remembers which.

## Slides tab

Every slide of the service, grouped by cue and numbered. The **Sanctuary / Live
stream** switch at the top right picks which output the thumbnails show. Click
a slide to put it on air. The live slide has a red frame.

**The end of a reading.** A reading shown by its title (the reader reads
from the book) has a step of its own between the title and the ending
("The Word of the Lord."), for the operator only: the screens keep the
title, and the step's card (dashed, *End of the reading · only here*) and
**NOW** in the right pane show the end of the last verse, as much as fits,
under **Listen for**. Press **Next** when the reader gets to those words,
for the ending. The step is there once the reading's text is in the
service (**Reading texts…**, or the parish's Bible file); without the text
the title goes straight to the ending.

## Editor tab

Edits the selected item. Changes reach every output about a third of a second
after you stop typing.

The item's **words** come first, then its **title** (and citation or hymn
number), any panel for its kind (psalm, reading, Gospel music, hymn,
preacher), and **Appearance** last. **Name in the service list** is saved in the service plan instead of
the item (e.g. "Processional Hymn" for *Lift Up Your Heads*). **More…** under
them holds the item's type, season and colour, its live-stream caption, and
**Edit the file (.ewm)…** (the Source view, for experienced users).

**Appearance** (closed at first; the two coloured chips show the
backgrounds) has a card for each screen, with a live preview and one
**Look**:

| Sanctuary | Live stream |
| --- | --- |
| As usual for the item's type | As usual for the item's type |
| Stained glass, light / colour / charcoal | Text on the left, camera on the right |
| Black, as hymn lyrics | Wide text on the left (hymns) |
| Blank: a black screen | Bar across the bottom |
| | Lower third over the camera |
| | Overlay: text on the left / wide text on the left / bar across the bottom, over the camera (only the panel, keyed) |
| | Full screen, as the sanctuary |
| | Camera only: nothing shown |

**More…** in each card has the details:

* **Background**: opens a picker with the built-in designs (drawn in the
  liturgical colour), the key colour, black, and your library images. **Choose
  image file…** uses any image where it is; **Import to library…** copies
  images into the `backgrounds/` folder beside the service plan.
* **Layout**, **Text** and **Fit**. *Auto* shows what the item gets from its
  type.
* **Use for all … items**: makes this look the service default for every item
  of the same type (for example, every Collect), so you set each background
  once.
* **Reset**: returns the item to its type's default. A **changed** badge marks
  an item with its own look.

See [backgrounds.md](backgrounds.md) for the layouts and their text areas.

* **Rows** are blocks. The dropdown (shown as the role's name until you
  point at the row or work in it) sets the speaker role, which sets the row's
  colour and the on-screen style (People is bold black; Rubric is red italic
  and never projected).
  In a hymn the dropdown has the song's parts instead: Verse 1, 2 … (one
  past the last), Refrain, Chorus, Antiphon, Bridge, Intro, Outro, Cantor, Choir,
  Call, All, Men, Women, This Side, That Side, Left Side and Right Side; a new row continues the
  verses, or answers Cantor or Call with All and alternates Men and Women,
  This Side and That Side, and Left Side and Right Side. (Choir /
  People for each verse is the psalm's.)
* Hover between rows for **( + ADD BLOCK )**. The new block continues the
  dialogue (after Priest comes People, after People the previous speaker). The
  small buttons beside it add a **§ Heading** (starts a new slide with a
  title), a **⎯ Slide break**, or a **♪ Music** snippet (an image).
* The **Words** bar above the rows has the same four (**+ Block**,
  **§ Heading**, **⎯ New slide**, **♪ Music**): each adds after the row you
  were last in, or at the end. It stays in view while the words scroll.
* **Sections:** a heading and the rows under it, up to the next heading.
  **▾** beside a heading folds its section away (**▸** shows it again), with
  how many blocks are folded; **▸ Fold all** / **▾ Show all** in the Words
  bar do every section. Folding only changes the Editor: the slides, bulletin
  and script are unchanged. Sections stay folded while the app is open, and
  a section opens by itself when a new row is added in it. A Prayer Book
  text (shown, not edited) can be folded too.
* A slide break's menu makes it a break on **Both screens**, the
  **Sanctuary only** or the **Live stream only**.
* Each line in a row is one line on screen. Press Enter for a new line,
  **Tab** / **⇧Tab** to indent or outdent it.
* Hover a row for ↑ ↓ ✕.
* **On-air protection:** while the item you are editing is on air, edits are
  held, and a red banner offers *Apply to screens* or *Discard*. Untick **Hold
  on-air edits** to apply them as you type.

**Undo** (↶, ⌘Z) and **Redo** (↷, ⇧⌘Z; Ctrl on Windows, and Ctrl+Y)
take back the last change to the open service and put it back again: text,
order, looks, settings, bulletin choices. Changes coming in quick succession
(typing) are one step; up to 100 steps are kept while the service is open.
In a text box (a title, a search) ⌘Z is the box's own undo, as is ⌘Z while
typing a bulletin line; Esc there undoes the line.

| Key (in a text row) | Does |
| --- | --- |
| ⌘B / ⌘I | Bold / italic |
| ⌘↩ | New block after this one |
| ⌫ in an empty row | Delete the row |
| ⌘S / ⇧⌘S | Save item / Save item as… |
| ⌥⌘S | Save service |

## Announcements (Google Slides)

Paste the deck's link in **⚙ Settings → Service settings → Slides and screens → Announcements deck**: the ordinary
sharing link (Share → Copy link) works. Share the deck as **Anyone with the
link can view**.

When a service with a deck opens, each computer shows the copy it has at
once and then downloads the deck again (as a PDF, from Google), once each
time the app runs, so both computers show the deck as it is now and number
its slides alike. The live-stream computer also downloads it again when the
sanctuary computer counts a different number of slides. The slides are shown
as pictures:

* **Before the service** is the first row of the service list, and a
  section at the top of the **Slides** tab with every slide; the one on
  screen is outlined. It repeats on the sanctuary screen, a slide every 9
  seconds (its picture in the service list changes with it only while it is
  on screen). Click its heading or a slide (or the **Before the service**
  button) to go back to it.
* An **Announcements** item set to **One time through** has one card per
  slide: **Next** / **Prev** step through them, and you can click any slide,
  in any order, to show it. Set to **Repeating**, it plays like Before the
  service.
* The number of slides is found automatically. After changing the deck in
  Google Slides, click **↻ Refresh slides** (Service settings → Slides and screens, or the Announcements
  item's Editor) to download it again.
* The slides are shown as still pictures (animations and embedded videos in
  the deck do not play). If the deck cannot be downloaded (for example a
  "Publish to web" link, or no internet), the screens fall back to Google's
  own player, which plays the deck by itself.

## Slides, presentations and web video

**+ Add** also offers **New slides (slide maker)**, and under **More… ▸**
**Slides from a PDF** (PowerPoint, Keynote), **Google Slides
presentation…** and **Web video** (YouTube, Facebook, Instagram). See [slides-and-video.md](slides-and-video.md).

## Sanctuary-only blanks, pictures and video

* **+ Add → Blank (sanctuary only)** adds a planned blank: the sanctuary
  screen goes black while the stream shows the camera. Rename it (e.g.
  "Blank during the sermon") in the Editor.
* Any item can be blank on one screen: in the Editor's **Backgrounds &
  layout**, tick **Blank on the sanctuary screen** (the stream is unaffected)
  or **Camera only on the stream** (the sanctuary is unaffected).
* In **Library → Media**, **Add (sanctuary only)** puts a picture or video
  full screen on the sanctuary while the stream shows the camera. **Add to
  service** shows it on both.

## Library tab

**Items**: built-in Rite I and Rite II texts (filter with the **Rite I** /
**Rite II** chips) and the items you have saved, by type, with previews of
both outputs. **Propers…** adds the day's Collect, readings and psalm from the
lectionary. **Media**: images and videos to show full screen, use as
backgrounds, or set as a psalm's music. **Add to service** (or double-click) puts a copy after the
selected cue. In the Editor, **Save to Library** keeps the selected item for
later services. See [library.md](library.md).

## The item's file (Source)

Editor → **More…** → **Edit the file (.ewm)…** shows the raw `.ewm` text of
the selected item; **← Editor** goes back. **Apply** parses it and applies it
(problems are listed with line numbers). **Revert** reloads it.

## Right pane

* **Sanctuary** and **Live Stream** previews show exactly what each
  output shows (the stream preview's checkerboard is transparent). One is
  large and the other small beside its name: click the small one to show it
  large, or choose **Sanctuary**, **Live Stream** or **Both** (both large)
  above them. Each computer remembers its choice; until one is made, the
  live-stream computer shows the live stream large and every other computer
  the sanctuary.
* **NOW / NEXT** name the current and following slide.
* **Prev / Next** step both screens together. Where the live stream runs
  the sanctuary's slides together (or splits a long one), one screen holds
  its slide while the other moves on; see
  [layouts.md](layouts.md#how-much-text-a-slide-holds).
* **Blackout** has its own row under Prev / Next. Under it, in a quieter
  row: **Clear Text**, **Clear Media** and **Before the service**. A button
  stays red while its effect is active. Clear Text and Clear Media reset when
  you move to another slide; Blackout stays on until you press it again.
* **Camera**, under Blackout, puts the [live camera](#live-camera-on-the-sanctuary-screen)
  full screen on the **sanctuary screen only** until you press it again (or
  Clear All, or Before the service); moving to another slide leaves it up. Blackout still wins over it.
* **Blackout** blacks out the **sanctuary screen only**; the live stream
  carries on. The **🔓** beside it locks Blackout as it is (on or off), on
  every computer: the button, **B** and Clear All cannot change it until you
  unlock it (**🔒**).
* **Stage message**: click **Stage message** to open the box (it stays open
  or closed as you leave it), then type and press Enter, or use a preset. It
  appears on the control screens and the [tablet remotes](#tablet-remote),
  never on the audience outputs. While a message is showing it is above the
  box, with **Clear**, even when the box is closed.
* On laptop screens (1440 pixels wide or less) the service list and the
  right pane are narrower, so the slides keep their room.

| Key (outside text fields) | Does |
| --- | --- |
| → ↓ Space PageDown | Next |
| ← ↑ PageUp | Previous |
| B | Blackout on/off (sanctuary only; not while locked) |
| C | The live camera on the sanctuary on/off |
| Esc | Clear text |
| M | Clear media |

## Two computers: sanctuary and live stream

One computer runs the service and the sanctuary screen; the other shows the
live-stream overlay and follows it, so every slide changes on both at once.

1. Put both computers on the same network (wired is best).
2. On the **sanctuary computer**, click the status pill at the right of
   the top bar ("One computer") → Connection to the other computer…, or
   ⚙ Settings → Connection to the other computer. Choose
   **Sanctuary computer**, then **Save** (the app restarts). The window lists
   this computer's address, e.g. `Sanctuary-Mac-mini.local` or
   `192.168.1.20`.
3. On the **live-stream computer**, open **Connection**, choose
   **Live-stream computer**, type that address and **Save**. The status then
   reads "Following <the sanctuary computer's name> ✓".
4. On each, open the screen it drives with the monitor icon (🖥): the sanctuary
   screen on the sanctuary computer, the stream on the live-stream computer.

The first time, macOS asks whether EpiscoPresenter may find devices on the
local network (on the live-stream computer) and accept incoming connections
(on the sanctuary computer): choose **Allow**. On a managed Mac, IT may need
to allow these. If the live-stream computer stays offline, check the
address, that both are on the same network, and that the sanctuary
computer's firewall allows EpiscoPresenter.

**Both computers have every control.** To keep the two operators from
undoing each other, a change made on one computer (Next, Back, Blackout,
Clear, Before the service) holds the other computer's controls for one
second: anything it presses in that second is ignored. A click on a slide
always goes through, and so do stage messages.

In the **Slides** tab the slide on screen moves to the second row whenever it
changes, so the slide before is just above it and the slides coming up are
in view below.

Pictures, PDFs and videos from the parish library are shown from each
computer's own copy of the library folder, so set the parish library folder
up on the live-stream computer as well (⚙ Settings → Parish library folder); services marked ready
are copied to it with their pictures. To go back to one computer, choose
**One computer for both**.

## Live camera on the sanctuary screen

A camera on the **sanctuary computer** can be shown on the sanctuary
screen: the video switcher's USB webcam output (an ATEM Mini shows up as a
webcam), a USB HDMI capture device fed by one of the switcher's HDMI
outputs, or any webcam. The live stream is not changed: it already has the
camera from the switcher.

1. Connect the camera to the sanctuary computer.
2. **⚙ Settings → Sanctuary camera…**: choose it (with a preview) and
   **Save**. The first time, macOS asks whether EpiscoPresenter may use the
   camera: choose **OK**. The choice is kept on this computer, by the
   camera's name. Until a camera is chosen the app never opens one.
3. **Camera** (key **C**, or **Camera** on the tablet remote) puts it full
   screen on the sanctuary. It stays up across slides until you press
   **Camera** again, Clear All or Before the service.
4. To plan it, give an item (the sermon, a baptism) the sanctuary look
   **Live camera: what the stream shows (no slide)**. The stream shows its
   usual look.

The switcher's USB output is its program: the camera with the stream
computer's slides keyed over it, the same picture as the stream. So while
the camera is up, the sanctuary shows the stream's words and none of its
own slide. Nothing on the stream changes.

The sanctuary screen opens the camera when it opens and keeps it running,
so it appears at once. The control screen's **Sanctuary** preview shows
the live picture too (a small copy, so it costs the computer little); the
slide thumbnails show **● Live camera**. If the camera is unplugged the slide stays up,
the button reads **Camera ⚠**, and the picture comes back by itself when it
is plugged in again. No sound is taken from the camera.

Camera access inside the app needs macOS 12 or later, or Windows 10 or 11.
On Windows, **Settings → Privacy & security → Camera** must have **Camera
access** and **Let desktop apps access your camera** on, and the first time
**Sanctuary camera…** opens, Windows may ask whether the app may use the
camera: choose **Allow**. The sanctuary screen itself never asks (a
question there would be full screen on the projector).

## Tablet remote

A tablet or phone on the same network steps through the service from its
web browser; nothing is installed on it. **⚙ Settings → Tablet remote…**
shows the address (`http://<this computer>:7878/`) and a QR code, and names
the tablets connected now; the top bar counts them ("· 1 tablet"). It is
served by the sanctuary computer (or a computer set up as one computer for
both).

The remote shows the slide on screen and the next one as text (who speaks,
the people's parts in bold), and the announcements deck as its slides'
pictures (looping in step with the screen before the service), with **Next** and **Back**, **Blackout**
(not while locked), **Hide words**, **Clear all**, a stage **Message**, and
the whole service to tap any slide or go back to **Before the service**. A
Bluetooth clicker paired with the tablet sends Next and Back. **View only**
(tap the name at the top) follows along without the buttons, for the
clergy. The one-second hold between computers applies to tablets as well.

The remote asks for the access code (the QR code includes it); see and
change it in **⚙ Settings → Tablet remote…**. See the [wiki page](../wiki/Tablet-Remote.md) for the
operator's steps.

## Follower (live-stream) computer

The same window, read-only: it follows the leader (the sanctuary computer)
and has every control (Next / Prev, slide clicks, the quick actions and
stage messages), held for one second after the leader changes something.
Edit and save on the leader. The window titles say **Sanctuary (Leader)**
and **Live Stream (Follower)**. (In the node configuration file the roles
are still written `master` and `slave`.)
