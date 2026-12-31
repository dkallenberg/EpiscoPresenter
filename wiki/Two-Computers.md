# Two computers

Many parishes run the sanctuary screen from one computer and the live
stream from another (the one connected to the streaming software or video
switcher). EpiscoPresenter keeps them in step: one computer runs the
service, and the other follows it, so every slide changes on both at once.

## Setting up

1. Put both computers on the **same network**. A wired connection is best.
2. On the **sanctuary computer**, click the status pill at the right of the
   top bar (**One computer**), then **Connection to the other computer…**;
   or use **⚙ Settings → Connection to the other computer…**. Choose **Sanctuary computer** and click **Save**. The
   app restarts.

   The window shows this computer's address, for example
   `Sanctuary-Mac-mini.local` or `192.168.1.20`, and its access code if it
   has one. Note them down.
3. On the **live-stream computer**, open the same window, choose
   **Live-stream computer**, type the sanctuary computer's address and
   access code (leave the code empty if it has none), and click **Save**.
4. On each computer, open the screen it drives with the **monitor icon**
   at the right end of the top bar: the sanctuary screen on the sanctuary computer, the stream on
   the live-stream computer.

The first time, macOS asks whether EpiscoPresenter may find devices on the
local network and accept incoming connections. Choose **Allow** on both.

Also set up the **parish library folder** on the live-stream computer
(**⚙ Settings → Parish library folder…**, the same as the sanctuary
computer's). Pictures, PDFs and videos are
shown from each computer's own copy, and services marked ready in
EpiscoBulletin are copied to both.

The window titles say which part each computer plays: **Sanctuary
(Leader)** and **Live Stream (Follower)**. The follower shows the leader's
service and follows it; change the service on the leader.

## What the top bar says

| On | Says | Means |
| --- | --- | --- |
| Sanctuary computer | **Live stream connected ✓** | All is well. |
| Sanctuary computer | **Waiting for the live-stream computer** | The other computer isn't connected yet. |
| Live-stream computer | **Following … ✓** | All is well. |
| Live-stream computer | **Not connected to the sanctuary computer** | See below. |

The dot beside the words is green when all is well. The pill turns gold
when the connection is lost (or the parish library folder can't be found).
Click it for the address, the delay between the computers, and the tablets
connected.

## Using the live-stream computer

The live-stream computer shows the same window but follows the sanctuary
computer. **Both computers have every control**: Next and Prev, clicking a
slide, Clear Text, Blackout, Before the service and stage messages. Edit
the service on the sanctuary computer.

To keep two operators from undoing each other, a change made on one
computer holds the other computer's controls for **one second**: anything
pressed there in that second is ignored. A click on a slide always goes
through, and so do stage messages.

## If it won't connect

* Check the address typed on the live-stream computer.
* If it says **invalid access token**, type the sanctuary computer's access
  code again: it is in the Connection window there, and changes when someone
  changes the [tablet remote's code](Tablet-Remote#the-access-code).
* Check both are on the same network (not one on guest Wi-Fi).
* Check the sanctuary computer's firewall allows EpiscoPresenter (on a Mac:
  System Settings → Network → Firewall).
* On a managed Mac, IT may need to allow local network access.

To go back to one computer, choose **One computer for both** in the
Connection window.
