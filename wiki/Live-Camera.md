# Live camera on the sanctuary screen

Show the camera on the sanctuary screen: the preacher in a large church, a
baptism, a wedding, the choir. The live stream doesn't change; it already
has the camera from the video switcher.

## Setting it up (once)

1. Connect the camera to the **sanctuary computer**:
   * an **ATEM Mini** (or another switcher with a USB webcam output): its
     USB-C cable. If the switcher streams to the internet by itself, the
     USB cable can come to this computer. Note that it carries the
     switcher's program, so the stream's lower thirds show too;
   * or a **USB HDMI capture device** fed by one of the switcher's HDMI
     outputs, set in ATEM Software Control to the camera you want;
   * or any **webcam**.
2. In EpiscoPresenter: **⚙ Settings → Sanctuary camera…**. Choose the
   camera; the window shows its picture. Click **Save**.
3. The first time, the computer asks whether EpiscoPresenter may use the
   camera. Choose **OK** (Mac) or **Allow** (Windows).
   * **Mac:** if you chose Don't Allow, go to System Settings → Privacy &
     Security → Camera, turn EpiscoPresenter on, and open the sanctuary
     screen again.
   * **Windows:** Settings → Privacy & security → Camera must have **Camera
     access** and **Let desktop apps access your camera** turned on.

The sanctuary screen never asks (a question there would appear full screen
on the projector).

The choice is kept on this computer only. Until a camera is chosen,
EpiscoPresenter never opens one.

## During the service

| | |
| --- | --- |
| **Camera** button (key **C**) | The camera full screen on the sanctuary. The button stays red while it's up. It stays up across slides until you press **Camera** again (or **Clear All** or **Before the service**). **Blackout** still blacks out the screen. |
| **Camera** on the [tablet remote](Tablet-Remote) | The same. |
| A planned item | In the Editor, **Appearance → Sanctuary**, choose the look **Live camera: what the stream shows (no slide)**. |

The **Sanctuary** preview on the control screen shows the camera's live
picture while it's up, so you can see what the congregation sees. (The
slide thumbnails show **● Live camera** instead.)

The ATEM's USB output is the same picture as the stream: the camera with
the stream computer's lower thirds and slides keyed over it. So while the
camera is up, the sanctuary shows the stream's words and none of its own
slide. The live stream's slides never change for the camera.

## If something's wrong

* **Camera ⚠** on the button: the sanctuary screen can't get a picture.
  Hover over it for the reason. The slide stays up instead. When the camera
  is plugged back in, the picture comes back by itself.
* **No camera in the list:** check the cable, then **Look again**. A camera
  that shows in Photo Booth or QuickTime (File → New Movie Recording) should
  show here too.
* **Not allowed:** see step 3 above.
* Camera access inside the app needs **macOS 12** or later, or **Windows 10
  or 11**.
