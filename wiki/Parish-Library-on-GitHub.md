# The parish library on GitHub

Instead of a shared Google Drive folder, EpiscoBulletin and EpiscoPresenter
can keep the parish library in a private **GitHub repository**. The apps
talk to GitHub themselves: nobody needs Git, a command line or GitHub
Desktop. This way is newer than Google Drive and still being tried.

**Who does what:**

* **One person** (the rector, parish administrator or whoever looks after
  the computers) sets GitHub up once
  ([Setting up GitHub](#setting-up-github-once-for-the-parish)).
* **Everyone else** only needs the repository's name and the key from that
  person, and no GitHub account
  ([Connecting each computer](#connecting-each-computer)).

## Why GitHub

A shared folder moves files one at a time, in its own order, and never
tells the computer that saved them whether they all arrived. Now and then a
service's plan reaches the presentation computer without one of its texts
(**⇣ Still arriving** or **⚠ Can't be read**).

GitHub keeps a history of saves. Each save goes up as one piece, a
service's plan with all its texts, and arrives on the other computers whole
or not at all. A computer that can't fetch part of a save changes nothing
and tries again a few seconds later. Every earlier version is kept (see
[Getting back an earlier version](#getting-back-an-earlier-version)).

## Setting up GitHub, once for the parish

About 10 minutes at **github.com** in a web browser.

### 1. An account and a repository

1. Make a free GitHub account for the parish (for example with the parish
   office's email address), or use your own.
2. Click the **＋** at the top right, then **New repository**. Name it, for
   example, `stjames-library`, and choose **Private**: the library holds
   the parish's licensed hymn words and readings. Leave everything else as
   it is and click **Create repository**.

### 2. The key

The apps use a *fine-grained personal access token* (the key) that may
change this one repository and nothing else.

1. Click your picture at the top right → **Settings** → **Developer
   settings** (at the bottom of the list on the left) → **Personal access
   tokens** → **Fine-grained tokens** → **Generate new token**.
2. **Token name:** `EpiscoPresenter`.
3. **Expiration:** the longest the parish is comfortable with. Put a
   reminder in the calendar a week before it ends (see
   [The key has expired](#the-key-has-expired)).
4. **Repository access:** **Only select repositories**, then the library
   repository.
5. **Permissions → Repository permissions → Contents:** **Read and
   write**.
6. Click **Generate token**, and copy it straight away: it starts
   `github_pat_`, and GitHub shows it only once.

### 3. Your computer first, then everyone else

Connect your own computer first (next section), using the computer with
the most complete library: it fills the empty repository. Then give each
person the **repository's name** (for example `stjames/stjames-library`)
and the **key**, as you would a password, not in an email to a list.
Anyone with the key can change the library.

## Connecting each computer

1. The **GitHub** tab: in EpiscoBulletin's **Welcome** window, which opens
   by itself the first time, or later from **⚙ Settings → Parish library
   folder…** (or **Parish library: Google Drive…**).
2. **Repository:** the name, for example `stjames/stjames-library`, or the
   repository's github.com address.
3. **Key:** paste it. It's kept on this computer, readable only by your
   user account.
4. In EpiscoBulletin, **your name**: it names your saves for the others.
5. **Start** in the Welcome window, or **Save** from ⚙ Settings.

The app checks the key by making a real change to the repository, and
refuses a key that can only read it. It then copies the library down
(*Copying the library from GitHub to this computer…*), a few minutes the
first time. From then on it checks GitHub every 15 seconds and sends a save
a few seconds after it's finished.

### Moving from Google Drive

1. On the computer with the most complete library, check the top bar says
   **Uploaded to Drive ✓**.
2. Connect it as above. Because the repository is new (empty, or only a
   README), everything in the Google Drive folder (the library, services
   and templates) goes up to it.
3. Once it says **✓ In step with GitHub**, connect the other computers.
   They copy the repository down. A computer that already has a file with
   different contents takes GitHub's and keeps its own aside (see
   [Two people changed the same thing](#two-people-changed-the-same-thing)).
4. Leave the Google Drive folder alone for a few weeks, as a backup.
   Nothing changes there any more.

Move the presentation computer on a weekday, not on Sunday morning, and
check that the coming Sunday's service shows **✓ On this computer**
afterwards.

## Day to day

Plan, **Mark Ready**, and the presentation computer has its own copy within
a minute, as with Google Drive (see
[Planning services](Planning-Services#sending-a-service-to-the-presentation-computer)).
What's different:

* **⇡ Not sent yet** beside a service on the Services screen: its changes
  are only on this computer so far. They go within a few seconds while the
  computer is online; keep the app open until the badge goes. Closing
  EpiscoBulletin sooner asks first: **Close when uploaded**, **Close anyway**, or
  **Keep open**.
* **⚙ Settings → Parish library…** says **✓ In step with GitHub · checked
  10:42**, *⇡ 3 changes not sent yet*, or what is wrong. In EpiscoBulletin,
  hovering over it shows the same.
* **"Open on another computer"** marks go through GitHub at most every 90
  seconds, so another computer may take up to two minutes to see that a
  service is open.

## Good to know

* **Files over 50 MB** (long videos) don't go to GitHub: they stay on the
  computer they were added on, and Parish library names them. Keep videos
  as web links (YouTube), or copy them onto the presentation computer by
  hand.
* **The repository only grows**, because it keeps every version. Services
  and texts are small; pictures are what make it big, so import only the
  ones you use.
* **Don't change the repository on github.com**, or the files in the app's
  copy while the app is running. Use the apps.
* **Removing a computer:** **Remove the key from this computer** on the
  GitHub tab signs it out; its copy stays. To stop a key working on every
  computer (a lost laptop, someone leaving), delete it on github.com
  (**Settings → Developer settings → Fine-grained tokens**) and give the
  others a new one.

### Where the app keeps its copy

One folder per repository, in:

* **Mac:** `~/Library/Application Support/org.episcopresenter.planner/github/`
* **Windows:** `%LOCALAPPDATA%\org.episcopresenter.planner\github\`

For EpiscoPresenter, `org.episcopresenter.app`.

## When something is wrong

### ⚠ in Parish library, or a gold ⚙ gear

Click **⚙ Settings → Parish library…** and read the message under the
GitHub tab. The app keeps working from this computer's copy meanwhile, and
catches up by itself once the problem is fixed.

| The message says | Do |
| --- | --- |
| *could not reach GitHub* | Nothing: no internet. It tries again every 15 seconds. |
| *GitHub is busy (rate limit)* | Nothing: it tries again shortly. |
| *No key on this computer* | Paste the key on the GitHub tab and **Save**. |
| *GitHub did not accept the key: it may have expired* | See [The key has expired](#the-key-has-expired). |
| *GitHub refused the key: it may read the repository but not change it* | On github.com, open the key (**Settings → Developer settings → Fine-grained tokens**) and set **Contents** to **Read and write**. Nothing changes in the app. |
| *Check the repository's name and that the key may read and write its contents* | The name is mistyped, the repository was renamed, or the key wasn't given that repository. |

### The key has expired

Whoever set GitHub up makes a new key, as in [The key](#2-the-key). Then on
each computer: **⚙ Settings → Parish library…** → **GitHub** tab → paste
the new key → **Save**. Changes made while the key had lapsed were kept on
the computer and go up as soon as the new key is in.

### ⇡ Not sent yet doesn't go away

Check the message in **⚙ Settings → Parish library…** (above). Otherwise,
leave EpiscoBulletin open with the computer awake until the badge goes:
changes on a computer that was shut down or put to sleep go up only once
it's back on.

Also check that the computer's date and time are right (set automatically).
In older versions, one file dated ahead of the computer's clock held back
every change on that computer, with no message: install the newest
EpiscoBulletin if the badge still won't go.

### The service didn't arrive on the presentation computer

1. On the EpiscoBulletin computer: the service is **✓ Ready**, has no
   **⇡ Not sent yet**, and Parish library says **✓ In step with GitHub**.
2. On the presentation computer: Parish library says **✓ In step with
   GitHub**, with the same repository.
3. Give it a minute: services are checked for about once a minute.

A service never arrives in part with GitHub, so the Google Drive steps for
a missing text aren't needed.

### Two people changed the same thing

When two computers change the same file at the same moment, the one that
reaches GitHub first wins. On the other computer, Parish library says which
file and where its own version was put: a `.conflicts` folder in the app's
copy (see [where the app keeps its copy](#where-the-app-keeps-its-copy)).
Open the service, compare, and make the change again by hand.

### Getting back an earlier version

The apps can't put an older version back by themselves, but every version
can be read on github.com:

1. Open the repository → `services` → the service's folder (its date and
   name) → `liturgies` → the item's file → **History**. Each line is a
   save, with who made it and when.
2. Click a save to see what it changed: lines taken out are shown in
   red, lines put in in green.
3. Copy the words you need and paste them into the item in the Editor.

Don't change files on github.com itself.
