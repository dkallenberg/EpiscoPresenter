# The parish library in Google Drive

EpiscoBulletin and EpiscoPresenter can reach the parish's shared folder in
Google Drive themselves, without Google Drive for desktop. Each computer
keeps a full copy of the folder and keeps it in step with Drive, so the
apps start quickly and the presentation computer never waits on the
internet during a service.

**Who does what:**

* **One person** (whoever owns the parish folder in Google Drive) sets up
  the parish's connection to Google once, shares the folder, and sends
  everyone the client file.
* **Everyone else** signs in with their own Google account and picks the
  folder ([Connecting each computer](#connecting-each-computer)).

## Setting up, once for the parish

About 15 minutes, signed in with the Google account that owns the parish
folder (a personal Gmail account works). Nothing in it costs money.

### 1. A Google Cloud project

1. Go to **console.cloud.google.com**.
2. At the top, open the project list and choose **New project**. Name it,
   for example, *EpiscoPresenter St James*, and click **Create**. Make sure
   the new project is selected at the top.
3. **Turn on Google Drive.** Menu ☰ → **APIs & Services → Library**. Search
   for **Google Drive API**, open it and click **Enable**.
4. **Describe the app.** Menu ☰ → **Google Auth Platform** (on older screens
   *APIs & Services → OAuth consent screen*) → **Get started**:
   * App name: *EpiscoPresenter*; user support email: yours.
   * Audience: **External**.
   * Contact email: yours. Agree to the policy and click **Create**.
5. **What the app may do.** **Google Auth Platform → Data Access → Add or
   remove scopes**. Tick `.../auth/drive` (*See, edit, create, and delete
   all of your Google Drive files*), click **Update**, then **Save**. The
   app only uses the parish folder you pick, but Google has no narrower
   permission that can reach a folder someone else shared with you.
6. **Publish it, without verification.** **Google Auth Platform →
   Audience → Publish app → Confirm**. The status becomes *In production*.
   Don't submit it for verification. Left in *Testing*, Google signs
   everyone out every 7 days.
7. **The client file.** **Google Auth Platform → Clients → Create client**:
   application type **Desktop app**, name *EpiscoPresenter*. Click
   **Create**, then **Download JSON**.

The file (named like `client_secret_….json`) is what every computer needs.
It isn't a password (each person still signs in with their own account),
but keep it within the parish: email it to the team, or pass it round on a
USB stick.

### 2. Share the parish folder

At **drive.google.com**, right-click the parish library folder → **Share**,
and add each person's Google address as an **Editor**, including the
account the presentation computer will sign in with.

## Connecting each computer

With the client file from whoever set it up:

1. The **Google Drive** tab: in EpiscoBulletin's **Welcome** window, which
   opens by itself the first time, or later from **⚙ Settings → Parish
   library folder…**.
2. **Add the client file…** and choose the JSON file.
3. **Sign in with Google…** Your browser opens Google's sign-in. Google says
   *"Google hasn't verified this app"*: click **Advanced**, then **Go to
   EpiscoPresenter (unsafe)**, then **Continue**. It's the parish's own
   project; Google says this about any app it hasn't reviewed. The browser
   then says you can close the tab.
4. **Choose the folder…**: your folders and those shared with you are
   listed, newest first. Search by name if it isn't there, and click the
   parish folder.
5. Your name (EpiscoBulletin), then **Start** (or **Save**, from ⚙ Settings).

The first copy takes a few minutes, pictures and videos included:
*Copying…* until it's done, then the Services screen and the Library fill
in.

### Moving from Google Drive for desktop

Choose the same folder on the **Google Drive** tab. The app makes its own
copy and leaves the one Drive for desktop syncs alone. Once it says it's in
step, you can stop syncing that folder, or quit Drive for desktop on that
computer.

## Day to day

* Changes made here go to Drive within a few seconds; changes made
  elsewhere arrive within about 10 seconds.
* In EpiscoBulletin the top bar shows, beside **Saved ✓**, whether the open
  service has reached Drive: **Uploading to Drive…**, then **Uploaded to
  Drive ✓**. Wait for *Uploaded* before shutting the computer down.
* Closing EpiscoBulletin before everything has gone asks first: **Close when
  uploaded**, **Close anyway**, or **Keep open**.
* **⚙ Settings → Parish library…** says **✓ In step with Google Drive**
  and when it last checked, or **⚠** and what is wrong.
* A large file that can't be sent or fetched (a video on a slow
  connection) doesn't hold up the rest; it's tried again every couple of
  minutes, and Parish library names it.
* When the same file changed on two computers, the later change wins.

## Good to know

* The sign-in is kept on this computer, readable only by your user
  account. The app never sees your password.
* Google Docs, Sheets and Slides files in the folder aren't copied (there's
  no file to copy). The announcements deck is fetched by its link instead.
* A file deleted in the app goes to the Drive trash, where it can be
  recovered for 30 days. In a folder shared from someone's My Drive, Google
  may let only the owner remove a file they own; then it stays in Drive and
  comes back.
* **Signing out:** **Sign out** on the Google Drive tab removes the sign-in
  from this computer; the copy stays. To remove the app's access entirely,
  go to **myaccount.google.com → Security → Your connections to third-party
  apps & services**, choose *EpiscoPresenter* and remove access.
* Don't change files in the app's own copy while the app is running:
  * **Mac:** `~/Library/Application Support/org.episcopresenter.planner/google-drive/`
  * **Windows:** `%LOCALAPPDATA%\org.episcopresenter.planner\google-drive\`

  (For EpiscoPresenter, `org.episcopresenter.app`.)

Something wrong? See [Troubleshooting](Troubleshooting#a-service-is-missing-a-text-or-missing-altogether).
