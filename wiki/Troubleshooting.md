# Troubleshooting

### "EpiscoPresenter is damaged and can't be opened" (Mac)

It isn't damaged; macOS quarantines apps that aren't signed by an Apple
developer. See [Installing](Installing#the-app-is-damaged-and-cant-be-opened).

### The screens don't appear

The output screens don't open by themselves. Click the **monitor icon** at
the right end of the top bar (it's red while its screen is closed, green
once it's open) and
choose **Full screen** on the right monitor.

### Swiping between desktops on the Mac

A full-screen output stays on every desktop of its monitor, so switching
desktops on the control screen leaves it showing. If it doesn't, close the
screen and open it again in **Full screen**.

### Blackout won't turn off (or on)

It's locked. Click **🔒** beside Blackout to unlock it.

### The live stream still shows text during Blackout

That's intended: Blackout is for the sanctuary screen only. To hide the
words on both, use **Clear Text** (Esc), or set the item's stream look to
**Camera only**.

### I can't edit the Creed (or another Prayer Book text)

Prayer Book texts are protected. Click **Make a parish version to edit** in
the Editor. See [Editing items](Editing-Items#prayer-book-texts-are-protected).

### A hymn saved to the library is called "Entrance Hymn"

Hymns saved before November 2026 could be named for their place. Delete it
in the Library, give the hymn its **Hymn #** and **Hymn title** in the
Editor, and click **Save to Library** again.

### "Save to Library" says the hymn needs a number or title

The item only has its place's name (*Entrance Hymn*). Fill in **Hymn #** or
**Hymn title** in the Editor first.

### The service didn't arrive on the presentation computer

* In EpiscoBulletin, check the service is marked **✓ Ready**. A service for
  this weekend that isn't shows on the presentation computer with
  **⚠ Not marked Ready**: click **Download** to copy it there anyway.
* On the presentation computer, click **⚙ Settings → Parish library…** and
  check it's the same shared folder, and that it says it is in step.
  With a folder synced by Google Drive for desktop, check Drive is running
  and the folder is **Available offline**. With the library on GitHub, see
  [Parish library on GitHub](Parish-Library-on-GitHub#the-service-didnt-arrive-on-the-presentation-computer).
* Give it a minute: services are checked for about once a minute.
* **⇣ Still arriving** on its card in the services list means the plan is
  there but some of its texts aren't yet. The presentation computer waits
  for them (and keeps any copy it already has) rather than take half a
  service. On the EpiscoBulletin computer: keep it on and online until its
  **Parish library** status says it is in step (with Google Drive for
  desktop, until Drive's icon says it's up to date). Changes made on a
  computer that was then shut down, or went to sleep, go up only once it
  is back on.
* **⟳ Updated in EpiscoBulletin** on the open service: click it to take the
  newer version (a service open on the screens is never replaced by
  itself).
* Still stuck after 10 minutes, or the service is missing from the
  Services screen altogether: see the next section.

### A service is missing a text, or missing altogether

This happens when the service's plan reached a computer but one of its
texts did not: **⇣ Still arriving** or **⚠ Can't be read** beside the
service (in versions before 0.2.6 the service was left off the list).
Hover over the badge to see which file is missing.

**1. Is the file in Google Drive?** At **drive.google.com**, open the parish
library folder → `services` → the service's folder (its date and name) →
`liturgies`, and look for the file the badge names.

* **It isn't there:** the computer the service was last changed on never
  sent it. Turn that computer on, open EpiscoBulletin, and wait until
  **⚙ Settings → Parish library…** says **✓ In step with Google
  Drive** (with Google Drive for desktop, until Drive's icon says it's up
  to date). If it shows ⚠, the message says why (often a sign-in to renew).
* **It is there:** this computer missed it. Do step 2 on this computer.

**2. Compare this computer's copy with Drive again** (for the app connected
to Google Drive itself; with Google Drive for desktop, quit and reopen
Google Drive instead).

1. Quit EpiscoBulletin or EpiscoPresenter on this computer.
2. Open the app's Google Drive folder:
   * **Mac:** in Finder, **Go → Go to Folder…** and paste
     `~/Library/Application Support/org.episcopresenter.planner/google-drive`
     (for EpiscoPresenter, `org.episcopresenter.app` in place of
     `org.episcopresenter.planner`).
   * **Windows:** in File Explorer's address bar, paste
     `%LOCALAPPDATA%\org.episcopresenter.planner\google-drive`
     (for EpiscoPresenter, `org.episcopresenter.app`).
3. Beside a folder with a long name of letters and numbers is a file with
   the same name ending in **.state.json**. Move that file to the Desktop
   (don't touch the folder).
4. Open the app again. It compares the whole folder with Drive and brings
   down anything missing, usually within a minute or two (**Copying…**
   under **⚙ Settings → Parish library…** until it's done).

Nothing is deleted by this. The one side effect: a file someone deleted in
Drive that is still on this computer is put back in Drive; delete it again
if it matters. Once all is well, the .state.json file on the Desktop can go
in the Trash.

On a Mac, steps 2 and 3 can be done in Terminal instead (with the app quit):

```bash
mv ~/Library/"Application Support"/org.episcopresenter.planner/google-drive/*.state.json ~/Desktop/
```

**3. On the presentation computer**, once the service shows **✓ On this
computer** on its card in the services list, open it (or click **⟳ Updated in
EpiscoBulletin** if it was already open).

For Sunday morning, print the [Sunday desk checklist](Sunday-Desk-Checklist).

### ⚠ or a gold ⚙ gear, or "the folder can't be found"

The parish library folder can't be reached. Click **⚙ Settings →
Parish library…** to see why (in EpiscoBulletin, hovering over it shows the
same). With the app connected to Google Drive itself, it's usually no
internet, or the sign-in has lapsed: open **Parish library…** and
**Sign in with Google…** again. With Google
Drive for desktop, it isn't running or isn't signed in. With the library on
GitHub, the message says what's wrong (most often an expired key): see
[Parish library on GitHub](Parish-Library-on-GitHub#when-something-is-wrong).
Either way the app
keeps working from this computer's copy and catches up by itself.

*"N files could not be copied yet"* means most of the folder is in step but
a few files (often a large video) could not be sent or fetched. The rest
carry on without them, small files (services and texts) first, and those
few are tried again every couple of minutes.

### The app takes a long time to start with a Google Drive folder

Connecting the app to Google Drive itself avoids this: it keeps a whole
copy on the computer (see [First-time setup](First-Time-Setup)). With
Google Drive for desktop, Drive normally downloads a file only when it's opened,
so a folder of many small files is slow the first time. On each computer,
right-click the parish library folder in Finder (or Explorer) and choose
**Google Drive → Available offline**, or set Google Drive to **Mirror
files** in its preferences. The apps also remember the list of services and
library items on each computer and re-read only what has changed, so the
first start after an update is the slowest.

### No new version is offered

The apps look for a newer version when they start, once the start-up
splash has finished bringing the library up to date, so leave the app open
a moment. After **Later**, the **Restart to update** note appears only once
the new version is fully downloaded. If there's still nothing, install the newest version by
hand from the
[Releases page](https://github.com/dkallenberg/EpiscoPresenter/releases)
(see [Installing](Installing#updating)).

### The two computers won't connect

See [Two computers](Two-Computers#if-it-wont-connect).

### A web video doesn't play

Check the internet connection and that the video can be embedded (private
and age-restricted videos can't). Instagram videos may need a click on the
sanctuary screen. If you're allowed to download the video, import the file
into **Library → Media** instead.

### The announcements don't show

Check the deck is shared as **Anyone with the link can view**, then click
**↻ Refresh slides** in **⚙ Settings → Service settings → Slides and screens**. If the deck can't
be downloaded, the screens fall back to Google's own player.

### A reading shows "[The text of … goes here]"

The reading has no text yet. See
[Bulletin and script](Bulletin-and-Script#reading-texts).

### When something goes wrong

Error messages say what to try first, with the technical details at the end
for whoever helps you. Please include those details if you report a
problem.

The apps also keep a log: what they did and what went wrong, a file for each
day, for the last 30 days. Click **⚙ Settings → Show log files** and send the
file for the day it happened. (The day changes at midnight UTC, so an
evening service may be in the next day's file.) The log has the names of
services, files and computers in it, but no passwords, keys or access codes.

### "Update this app to open it"

The service was saved by a newer version of EpiscoBulletin than this
computer can read. Update EpiscoPresenter here: **⚙ Settings → Updates…**.
A copy made earlier is kept until then.

### "This service has settings this version doesn't know"

It was saved by a somewhat newer version. It opens and can be used; the
settings named are kept when it is saved, but do nothing on this computer
until it is updated.
