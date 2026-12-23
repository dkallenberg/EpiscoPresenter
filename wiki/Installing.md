# Installing

There are two apps. Install **EpiscoBulletin** on the computers used for
planning and making bulletins, and **EpiscoPresenter** on the computer (or two computers) that
run the screens on Sunday. They can be installed side by side on the same
computer.

## Where to get them

Download the installers from the project's
[Releases page](https://github.com/dkallenberg/EpiscoPresenter/releases).
Open the newest release and choose, under **Assets**:

| | EpiscoBulletin | EpiscoPresenter |
| --- | --- | --- |
| **Mac** (Apple silicon and Intel) | `EpiscoBulletin_…_universal.dmg` | `EpiscoPresenter_…_universal.dmg` |
| **Windows** | `EpiscoBulletin_…_x64-setup.exe` | `EpiscoPresenter_…_x64-setup.exe` |

A release marked **Pre-release** is a beta: its number ends in
`-beta.1`, `-beta.2` and so on (`0.3.2-beta.1`), and the full release that
follows drops the ending (`0.3.2`). Windows also has `.msi`
installers, for IT departments that deploy software.

## On a Mac

1. Open the `.dmg` file and drag the app into **Applications**.
2. Open it from Applications.

### "The app is damaged and can't be opened"

The apps are not yet signed with an Apple Developer ID, so a Mac that
didn't build the app quarantines it when it arrives by download, AirDrop,
email or a cloud drive. It isn't damaged. Open **Terminal** and run, once:

```bash
xattr -dr com.apple.quarantine /Applications/EpiscoPresenter.app
```

and for EpiscoBulletin:

```bash
xattr -dr com.apple.quarantine /Applications/EpiscoBulletin.app
```

If instead macOS says the app is from an **unidentified developer**,
Control-click the app and choose **Open**, or go to **System Settings →
Privacy & Security** and click **Open Anyway**.

### A Mac managed by your diocese or IT department

A managed Mac may not let you run the Terminal command or choose **Open
Anyway**. Ask whoever manages the Mac to allow the app (or to run the
command above with an administrator account). EpiscoPresenter also asks for
**local network** access the first time it connects two computers; IT may
need to allow that too.

## If you have EpiscoPlanner

EpiscoBulletin is the new name of EpiscoPlanner. It opens the same services,
library and settings; there is nothing to move.

* **Windows:** the update (or the new `-setup.exe`) puts EpiscoBulletin in
  the Start menu and removes EpiscoPlanner. A taskbar pin has to be made
  again. If EpiscoPlanner was installed from the `.msi`, install the new
  `.msi`, which replaces it.
* **Mac:** the first time it opens after the update, the app renames itself
  from EpiscoPlanner to EpiscoBulletin in Applications and opens again. If
  the Mac doesn't allow that, it works just the same under the old file
  name; quit it and rename it in Finder if you like. If you install from the
  `.dmg` instead, move the old EpiscoPlanner to the Trash.

## On Windows

Run the `-setup.exe`. It installs for you alone (no administrator needed)
and adds the app to the Start menu. The app needs Microsoft's **WebView2**
runtime; if the computer doesn't have it, the installer downloads it, so
install while online.

The installers are not signed by Microsoft, so Windows SmartScreen says
**"Windows protected your PC"**: click **More info**, then **Run anyway**.

## Updating

The apps update themselves. When an app opens, a splash screen shows while
the parish library is brought up to date (from Google Drive or GitHub,
then this computer's copy, and in EpiscoPresenter the services marked
Ready), with one line naming the file being downloaded. **Continue**
appears after a few seconds if you'd rather start working: the library goes
on updating behind the window.

Then the app looks for a newer version (a full release, or a beta too if
this computer takes betas). If there is one, it asks **Do you want to
upgrade now?**, naming the version and whether it is a beta:

* **Upgrade now** downloads it, installs it and opens the app again (about
  a minute; in EpiscoPresenter the output screens close meanwhile).
* **Later** downloads it in the background; a note at the top of the window
  then offers **Restart to update** whenever suits you.

Nothing is installed until someone says so, so an update never interrupts a
service. In EpiscoPresenter, if a service is already on the screens when the
check finishes, it doesn't ask: the update downloads for later, and the
note waits until the screens are idle (nothing taken yet, or the sanctuary
blacked out). If a screen is open, **Restart to update** asks first: the
screens close for about a minute while it restarts.

**Betas or full releases.** **⚙ Settings → Updates…** shows the version
installed and sets what this computer takes:

* **Full releases only:** tested versions. EpiscoPresenter starts this way,
  because it runs Sunday's services.
* **Include betas:** new features to try before they're finished.
  EpiscoBulletin starts this way.

A computer on a beta is offered the next beta of the same version
(0.3.2-beta.1, then 0.3.2-beta.2) and then its full release (0.3.2).
Choosing full releases doesn't go back from a beta already installed; the
next full release replaces it. **Check now** looks for a newer version
straight away.

You can also install a new version over the old one by hand, from the
Releases page. Either way your services, library and settings are kept:
they are in the parish library folder and the app's own settings folder,
not inside the app.
