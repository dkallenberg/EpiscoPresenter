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
3. The first time, macOS asks whether EpiscoPresenter may use the camera.
   Choose **OK**. (If you chose Don't Allow: System Settings → Privacy &
   Security → Camera, turn EpiscoPresenter on, and open the sanctuary screen
   again.)

The choice is kept on this computer only. Until a camera is chosen,
EpiscoPresenter never opens one.

## During the service

| | |
| --- | --- |
| **Camera** button (key **C**) | The camera full screen on the sanctuary. The button stays red while it's up. The next slide takes it down, as do **Clear All** and **Before the service**. **Blackout** still blacks out the screen. |
| **Camera** on the [tablet remote](Tablet-Remote) | The same. |
| A planned item | In the Editor, **Appearance → Sanctuary**, choose the look **Live camera, words in a lower third**. Or under **More…**, the background **Live camera (sanctuary)**. |

The sanctuary preview shows **● Live camera** where the camera will be.

The live stream's slides never change for the camera. To move the
sanctuary's lower-third box or change its type: **⚙ Settings → Slide
layouts… → Sanctuary · Lower Third (live camera)**. The stream's own Lower
Third is separate.

## If something's wrong

* **Camera ⚠** on the button: the sanctuary screen can't get a picture.
  Hover over it for the reason. The slide stays up instead. When the camera
  is plugged back in, the picture comes back by itself.
* **No camera in the list:** check the cable, then **Look again**. A camera
  that shows in Photo Booth or QuickTime (File → New Movie Recording) should
  show here too.
* **Not allowed:** see step 3 above.
* Camera access inside the app needs **macOS 12** or later.
