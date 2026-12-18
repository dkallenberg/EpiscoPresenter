# Tablet remote

Step through the service from an iPad, an Android tablet or a phone: from
the back of the church, from the choir, or from the lectern. Nothing is
installed on the tablet. The sanctuary computer serves the remote as a web
page, and the tablet opens it in its browser.

## Opening it

1. Put the tablet on the **same Wi-Fi network** as the sanctuary computer.
2. On the sanctuary computer: **⚙ Settings → Tablet remote…**. The window
   shows a **QR code** and an address such as `http://192.168.1.20:7878/`.
3. On the tablet, point the camera at the code (or type the address into
   Safari or Chrome).

The remote works when EpiscoPresenter is set up as the **Sanctuary
computer** or as **One computer for both**. On the live-stream computer the
window gives the sanctuary computer's address instead. The first time,
macOS asks whether EpiscoPresenter may accept incoming network connections:
choose **Allow**.

To keep it handy, add it to the tablet's home screen: on an iPad,
**Share → Add to Home Screen**; on Android, **⋮ → Add to Home screen**. It
then opens full screen like an app.

## Using it

| Part | What it does |
| --- | --- |
| **On screen** | The words of the slide on the sanctuary screen now. Before the service and at the announcements, the Google Slides slide itself. |
| **Next** | The slide that comes next. |
| **Next ▶** and **◀ Back** | Step both screens, as the computer's own buttons do. |
| **Service** (the list) | Every item; tap one to see its slides, tap a slide to show it. **Before the service** goes back to the announcements. |
| **Blackout** | The sanctuary screen black (the live stream carries on). Locked on the computer, it can't be changed from the tablet. |
| **Camera** | The [live camera](Live-Camera) full screen on the sanctuary until you turn it off (the live stream carries on). |
| **Hide words** / **Clear all** | As on the computer. |
| **Message** | A message to the people on stage (*Slow down*, *Mic is off* …). It shows at the top of every remote and on the computer until someone clears it. |

The announcements show as pictures, as on the screen: while they repeat
(before the service, or an announcements item set to loop), the picture
changes with the screen every 9 seconds, and the list shows every slide with
the one showing now outlined. An announcements item set to step through
shows each slide's picture in the list, to tap. The pictures come from the
sanctuary computer's downloaded copy of the deck, so it must have shown or
checked the deck once (it does when the service opens). They need a recent
tablet (iPadOS 17.4 or later, or Chrome 119 or later); an older one shows
"Announcements" in words instead.

The remote is always dark, so it doesn't light up the person holding it in
a dim church.

On an iPad held upright, **Now** and **Service** at the top switch
between the two halves.

A **Bluetooth presentation clicker or page-turner pedal** paired with the
tablet works too: → / Page Down / Space for Next, ← / Page Up for Back,
**B** for Blackout.

The name at the top left shows the connection: green when connected. If
Wi-Fi drops, a red note says so, the buttons are greyed out and the remote
reconnects by itself. Nothing pressed while it was away is sent later.

The status pill in the computer's top bar counts the tablets connected
(**· 1 tablet**); click it to see them by name, or use **⚙ Settings →
Tablet remote…**.

### Two people pressing at once

The tablet has the same rule as two computers: after one of them changes
the slide, anything another one presses in the next second is ignored, so
two people pressing Next at once move one slide, not two. Tapping a slide in
the list always goes through.

## View only

Tap the name at the top left: **View only** follows the service without
any buttons. It suits the clergy or a reader who wants to see what's on the
screen and what's next, and the operator's messages. Give the tablet a name
there too (*Rector's iPad*); the computer shows it.

## Keep the screen on

Set the tablet's **Auto-Lock** (iPad: **Settings → Display & Brightness**)
or **Screen timeout** (Android) to the longest setting during the service.
If the tablet does sleep, the remote reconnects when it wakes.

## An access code

Anyone on the network who has the address can use the remote. On a shared
or public Wi-Fi network, set an access code. There's no setting for it in
the app yet, so it goes in EpiscoPresenter's settings file, `node.json`:

1. Quit EpiscoPresenter on the sanctuary computer.
2. Open `node.json` in a text editor (TextEdit or Notepad):
   * **Mac:** Finder → **Go → Go to Folder…** →
     `~/Library/Application Support/org.episcopresenter.app/`
   * **Windows:** File Explorer's address bar →
     `%APPDATA%\org.episcopresenter.app\`
3. Change the line `"access_token": null,` to
   `"access_token": "your-code",` (keep the quotation marks and the comma),
   save, and open EpiscoPresenter again.
4. With a live-stream computer, do the same there with the same code (see
   [Two computers](Two-Computers)).

The QR code then carries the code, so a tablet that scans it needs nothing
more. Otherwise the remote asks for it.

## If it won't connect

* Check the tablet is on the same Wi-Fi as the computer, not on mobile data
  or a guest network that keeps devices apart.
* Check the computer's firewall allows EpiscoPresenter
  (macOS: **System Settings → Network → Firewall → Options**).
* If **⚙ Settings → Tablet remote…** says the computer is not on a network,
  see [Troubleshooting](Troubleshooting).
* After an update to EpiscoPresenter, the remote may ask to be reloaded:
  pull down to refresh, or close and reopen it.
