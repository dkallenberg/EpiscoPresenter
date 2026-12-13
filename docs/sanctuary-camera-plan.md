# Plan: the live camera on the sanctuary screen

Status: **built** (the Camera button and key C, the tablet button, the
Live camera background and look, ⚙ Settings → Sanctuary camera…).
**Tried on a Mac:** a MacBook Air's FaceTime camera works in the app, so
camera access inside the app works on macOS (step 2 below). Still to try:
the ATEM itself on the sanctuary Mac. What changed from the plan:

* The camera **comes down on the next slide** (and with Clear All and Before
  the service), as Clear Text does, so an operator who forgets it cannot
  leave the congregation without the words. A planned item uses the Live
  camera look instead.
* The chosen camera is kept in the app's own storage on that computer
  (by name), not in `node.json`: it is set in the app, never by hand.
  Until one is chosen the app never opens a camera, so a computer without
  one is never asked for camera permission.
* The warning is on the **Camera** button (**Camera ⚠**), not the 🖥 icon.
* **No words are drawn over the camera on the sanctuary.** The ATEM's USB
  output is its program, which already has the stream computer's slides
  keyed over the camera, so the sanctuary's slide simply isn't shown while
  the camera is up (planned or by the button). The planned look is **Live
  camera: what the stream shows (no slide)**.
* **The live stream's slides are unchanged.** Every stream screen of the
  example service, with the camera on and off, draws exactly as before
  this work.
* wry (the web view layer) already grants camera requests on macOS 12+, so
  no permission code was needed: only `NSCameraUsageDescription` in
  `Info.plist` and the camera entitlement (`src-tauri/Entitlements.plist`).

The ATEM Mini Extreme plugs into the **live-stream computer** by USB and shows
up there as a webcam. The **sanctuary screen** is drawn by the **sanctuary
computer**, a different machine. So the picture has to get from one computer
to the other before EpiscoPresenter can show it. That is the main decision.
Once the picture is on the sanctuary computer, the software work is the same
whichever way it got there.

## Step 1: get the picture to the sanctuary computer

**Chosen: the ATEM's own USB webcam output, moved to the sanctuary Mac.**
The ATEM streams to the internet by itself over Ethernet, so the live-stream
computer does not need the USB feed. The stream computer still sends its
overlay into the ATEM by HDMI, as now. The ATEM's USB output carries the
**program**, the same picture as the stream, so it includes any lower thirds
the ATEM keys over it. If the sanctuary should not show them, change the
USB output's source in ATEM Software Control, if the firmware offers it, or
fall back to option A with a camera input on an HDMI output. See the answers
at the end.

| Option | How | Delay | Cost | Verdict |
| --- | --- | --- | --- | --- |
| **A. HDMI out → USB capture (recommended)** | Run a cable from one of the ATEM Mini Extreme's two HDMI outputs to a USB HDMI capture device on the sanctuary computer. The sanctuary computer then sees its own webcam. | 1–3 frames | About $20–$150 for the capture device, plus a long HDMI cable or an HDMI-over-Ethernet extender | Simplest and most reliable. Works even if the live-stream computer is off or busy, and adds no load to the network or to the computer doing the stream. |
| B. Send it over the network | The live-stream computer opens the ATEM webcam and sends it to the sanctuary computer over the LAN (WebRTC, connected through the existing sync connection on `:7878`). | About 100–300 ms, more on Wi‑Fi | Software only | Possible, but the live-stream computer has to encode a second video while it streams. On Windows the streaming software may hold the webcam so no other program can open it. The delay shows when the preacher's lips are visible. Keep this as a fallback. |
| C. No software | An HDMI switch in front of the sanctuary projector or TV, fed by the ATEM's HDMI out and the sanctuary computer. | None | About $30 | Works today, but someone has to press a button on the switch, nothing ties it to the service, and the tablet remote cannot control it. |
| (One computer for both) | If one computer runs both screens, the ATEM webcam is already on it. | 1–3 frames | — | Nothing extra needed. Step 2 is all of the work. |

**ATEM settings for option A.** In ATEM Software Control, set the HDMI output
that goes to the sanctuary to the source you want there. A camera input
shows that camera only. **Program** includes whatever the ATEM keys on top,
such as the stream's lower thirds, which the sanctuary usually does not
want. Pick a camera input, or turn the keyer off for that output if the
switcher model allows it. Check that the capture device works at 1080p30 or
1080p60 as a normal UVC webcam, with no driver needed, on the sanctuary
computer's operating system.

## Step 2: the software (on whichever computer has the camera)

### What the operator gets

1. **⚙ Settings → Sanctuary camera…** picks the capture device from a list,
   with a live preview, and remembers it by name.
2. A **Camera** quick action (and the key **C**) puts the live camera full
   screen on the sanctuary and takes it down again. The live stream does not
   change. It also appears on the tablet remote.
3. A **Live camera** look in the Editor's **Backgrounds & layout**, so a
   planned item can show the camera on the sanctuary, for example the
   sermon, a baptism or a wedding.
4. The top bar's 🖥 icon shows when the camera is chosen but missing (red,
   with "Sanctuary camera not found" on hover), as it does for closed screens.

### How it is built

| Piece | Change | Where |
| --- | --- | --- |
| Device choice | `displays.sanctuary_camera: Option<String>` (the device's label) in `node.json`. Kept per computer, because each computer has its own devices. Matched by label, because browser device IDs change. | `crates/episco-sync` node config, `src-tauri/src/windows.rs` |
| Live toggle | `Command::SetCamera { on }` / `ToggleCamera` and `PresentationState.camera: bool`, following the pattern of `blackout`. Navigation does **not** reset it; a cue whose look shows the camera turns it on for that cue only. Unit tests in `state.rs`. | `crates/episco-core/src/state.rs` |
| Planned camera | `background: camera` as another `Look` background value, so it layers and round-trips through `.ewm` and service plans like `key`. Document it in `ewm-format.md` and `backgrounds.md`. | `crates/episco-core/src/look.rs`, parser and writer |
| Drawing | A camera layer in `render.js`: one `<video muted playsinline>` fed by `getUserMedia({ video: { deviceId, width: 1920, height: 1080 }, audio: false })`. Opened **once** when the sanctuary window opens and kept running behind the slides, so it appears instantly with no start-up delay. Not redrawn on every state change, as is already done for playing videos (`keepVideo`). Blackout still wins over it. | `ui/js/render.js`, `ui/output/sanctuary.html` |
| Stream output | Ignores `camera` and `background: camera`: the stream already carries the camera through the ATEM and shows the key colour there. | `ui/js/render.js` (`renderOutput`, `output === "stream"`) |
| Control previews | The sanctuary thumbnail shows a "LIVE CAMERA" placeholder rather than opening the device a second time. The Settings window shows the real preview. | `ui/js/control/` |
| macOS permission | Add `NSCameraUsageDescription` to `Info.plist` ("Shows the live camera on the sanctuary screen"). If the app is signed with the hardened runtime, add the `com.apple.security.device.camera` entitlement. | `src-tauri/Info.plist` |
| Webview permission | Grant camera access to our own windows without asking at every launch: WKWebView on macOS (`requestMediaCapturePermissionFor…`, macOS 12+), WebView2 `PermissionRequested` on Windows. Check what the installed `wry` already does before writing anything. | `src-tauri/src/lib.rs` / `windows.rs` |
| CSP | Allow `mediastream:` in `media-src` if WebKit requires it for `srcObject`. | `src-tauri/tauri.conf.json` |
| Tablet remote | A **Camera** button next to Blackout. | `crates/episco-sync/remote/` |
| Docs | Operator guide section and a wiki page. | `docs/operator-guide.md`, `wiki/` |

No audio is captured, so the sanctuary loudspeakers can never feed back.

### Failure behaviour

* Device missing or unplugged: the sanctuary shows the slide underneath (or
  black on a planned camera item), the 🖥 icon goes red, and the camera layer
  retries every few seconds. When the device comes back, the picture returns
  without the operator doing anything.
* Permission refused: Settings says so and explains how to allow it in
  System Settings → Privacy & Security → Camera.

## Order of work

1. **Hardware test (no code):** connect the ATEM HDMI out to a capture device
   on the sanctuary computer and confirm that it appears as a webcam (for
   example in Photo Booth, the Camera app or a browser test page).
2. **Spike (half a day):** a hidden test page in the sanctuary window that
   calls `getUserMedia` on that device inside the Tauri app, on the parish's
   real macOS (or Windows) version. This settles the permission and CSP
   questions above, which are the only real unknowns. The app's minimum is
   macOS 11; camera access in WKWebView is shaky before macOS 12. If the
   sanctuary computer runs macOS 11, either raise the minimum or test there
   first.
3. Core: `Command`, `PresentationState.camera` and the `camera` background,
   with tests.
4. Sanctuary rendering, device setting, the 🖥 warning.
5. Quick action, key **C**, the Editor background choice, the tablet button.
6. Docs.
7. Only if option A is ruled out: option B (WebRTC over the sync connection)
   as a separate project.

## Answers from the parish

* The sanctuary computer is a **Mac**. Only the macOS rows above apply
  (`Info.plist`, the entitlement, WKWebView permission). The Windows notes
  can be skipped.
* The ATEM is about **4 feet** from the sanctuary computer, so a 6 ft
  USB-C cable (or HDMI cable) reaches it.
* The ATEM streams by itself (no OBS), so its USB output can move to the
  sanctuary Mac.
* The feature works with **any camera macOS lists** (USB webcams, capture
  devices, the ATEM, an iPhone as Continuity Camera), picked by name in
  Settings.

## Still open

* Which macOS version the sanctuary Mac runs (macOS 12 or later avoids the
  WKWebView camera-permission risk).
* Should the sanctuary show a fixed camera or the ATEM's program (what the
  stream shows, without the lower thirds)?
