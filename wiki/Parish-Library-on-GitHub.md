# The parish library on GitHub

Instead of a shared Google Drive folder, EpiscoPlanner and EpiscoPresenter
can keep the parish library in a private **GitHub repository**. The apps
talk to GitHub themselves: nobody needs Git, a command line or GitHub
Desktop. This way is newer than Google Drive and still being tried, so
read [Why GitHub](#why-github) before choosing it.

**Who does what:**

* **One person** (the rector, parish administrator or whoever looks after
  the computers) sets GitHub up, once: the repository and the key
  ([Setting up GitHub](#setting-up-github-once-for-the-parish)), then
  connects their own computer first.
* **Everyone else** only needs the repository's name and the key from that
  person, and enters them on their own computer
  ([Connecting each computer](#connecting-each-computer)). They don't need
  a GitHub account.

## Why GitHub

A shared folder moves files one at a time, in its own order, and never
tells the computer that saved them whether they all arrived. Now and then a
service's plan reaches the presentation computer without one of its texts
(**⇣ Still arriving** or **⚠ Can't be read**).

GitHub keeps a **history of saves**. Each save goes up as one piece (a
service's plan and all its texts together) and arrives on the other
computers whole, or not at all:

* A computer that can't fetch part of a save changes nothing and tries
  again a few seconds later. It never has half a service.
* The planner shows when a save has gone: **⇡ Not sent yet** beside a
  service on the Services screen until it's on GitHub, and
  **⚙ Settings → Parish library…** says **✓ In step with GitHub**
  or what is wrong.
* Every earlier version is kept: on github.com, open the repository, then
  the file, then **History**.
* When two computers change the same file at the same moment, the first to
  send wins. The other computer's version is kept on that computer (see
  [Two people changed the same thing](#two-people-changed-the-same-thing)).

## Setting up GitHub, once for the parish

One person does this, about 10 minutes at **github.com** in a web
browser. Everyone else can skip to
[Connecting each computer](#connecting-each-computer).

### 1. An account

Make a free GitHub account for the parish (for example with the parish
office's email address), or use one person's own account.

### 2. The repository

Click the **＋** at the top right, then **New repository**:

* **Repository name:** for example `stjames-library`.
* Choose **Private**. (The library holds the parish's licensed hymn words
  and readings, so it must not be public.)
* Leave everything else as it is, and leave the repository empty.
* Click **Create repository**.

### 3. The key

The apps use a *fine-grained personal access token* (the key) that may
change this one repository and nothing else.

1. Click your picture at the top right → **Settings** → **Developer
   settings** (at the bottom of the list on the left) → **Personal access
   tokens** → **Fine-grained tokens** → **Generate new token**.
2. **Token name:** `EpiscoPresenter`.
3. **Expiration:** as long as the parish is comfortable with (up to a
   year). Put a reminder in the calendar a week before it ends; a new key
   is made the same way (see [The key has expired](#the-key-has-expired)).
4. **Repository access:** **Only select repositories**, then choose the
   library repository.
5. **Permissions → Repository permissions → Contents:** **Read and
   write**. (GitHub adds *Metadata: Read-only* by itself; leave it.)
6. Click **Generate token**, and **copy** it straight away: it starts
   `github_pat_` and GitHub shows it only once.

Then connect your own computer first (next section), so the repository
holds the library before anyone else connects. Then give each person the
**repository's name** (for example `stjames/stjames-library`) and the
**key**, as you would a password (not in an email to a list). Anyone with
the key can change the library.

> **Each person their own key (optional).** People with their own GitHub
> accounts can be added to the repository (in the repository, **Settings →
> Collaborators → Add people**) and make their own key the same way. Each
> save in the history then carries their GitHub name as well as the name
> they gave the app.

## Connecting each computer

On every computer with EpiscoPlanner or EpiscoPresenter, with the
repository's name and the key from whoever set GitHub up:

1. The **GitHub** tab: in EpiscoPlanner's **Welcome** window, which opens
   by itself the first time, or later from **⚙ Settings → Parish library
   folder…** (or **Parish library: Google Drive…**).
2. **Repository:** `owner/name`, for example `stjames/stjames-library`, or
   paste the repository's github.com address.
3. **Key:** paste the key. It's kept in the app's settings folder on this
   computer, readable only by your user account.
4. In EpiscoPlanner, **your name**: it's shown to others as who changed
   what, and names each save in GitHub's history.
5. Click **Start** in the Welcome window, or **Save** from ⚙ Settings.

**Start** (or **Save**) checks the key with a real change to the repository. A key whose
Contents permission is only *Read-only* is refused, with a message saying
how to fix it.

* **The first computer** (the person who set GitHub up) fills the empty
  repository with its library. (Choose the computer with the most complete
  library, normally the rector's or the parish administrator's.)
* **Every other computer** copies the library down: *Copying the library
  from GitHub to this computer…* until it's done, a few minutes the first
  time.

From then on each computer checks GitHub every 15 seconds, and sends a save
a few seconds after it's finished.

### Moving from Google Drive

1. On the computer with the most complete library, check the top bar says
   **Uploaded to Drive ✓**.
2. **⚙ Settings → Parish library folder…** → **GitHub** tab → the
   repository and key → **Save**. Because the repository is new (empty, or
   only a README), everything in the Google Drive folder (the library,
   services and templates) is copied into it. Hover over
   **⚙ Settings → Parish library…** to watch it go up.
3. Once it says **✓ In step with GitHub**, connect the other computers the
   same way. The repository isn't new any more, so they copy it down. A
   computer that already has a file with different contents takes GitHub's
   and keeps its own aside.
4. Leave the Google Drive folder as it is for a few weeks, as a backup.
   Nothing changes there any more.

The presentation computer moves the same way. Do it on a weekday, not on
Sunday morning, and check that the coming Sunday's service shows
**✓ On this computer** afterwards.

## Day to day

Everything works as with Google Drive: plan, **Mark Ready**, and the
presentation computer has its own copy within a minute (see
[Planning services](Planning-Services#sending-a-service-to-the-presentation-computer)).
What's different:

* **⇡ Not sent yet** beside a service on the Services screen: changes to
  it are on this computer only so far. They go to GitHub within a few
  seconds while the computer is online. Keep the app open until the badge
  goes.
* **The Parish library status**: in EpiscoPlanner, hover over
  **⚙ Settings → Parish library: GitHub · owner/name…** to see
  **✓ In step with GitHub · checked 10:42**, *⇡ 3 changes not sent yet*,
  or what is wrong (⚠). In either app, clicking it shows the same line
  under the GitHub tab.
* **Closing the planner** before everything has gone asks first:
  **Close when uploaded** (it closes by itself once everything is sent),
  **Close anyway**, or **Keep open**.
* **"Open on another computer"** marks go through GitHub at most every 90
  seconds, so another computer may take up to two minutes to see that a
  service is open.

## Good to know

* **Pictures and videos** go up too, except files over **50 MB**, which
  GitHub refuses. They stay on the computer they were added on, and the
  Parish library status names them. Keep long videos as web links
  (YouTube), or copy them onto each presentation computer by hand.
* **Don't change the repository on github.com**, and don't change the
  files in the app's own copy (below) while the app is running. Use the
  apps.
* The repository's history grows with every save. Years of a parish's
  services are well within what GitHub allows for free.
* **Removing a computer:** **Remove the key from this computer** (on the
  GitHub tab) signs this computer out; its copy of the library stays. To
  stop a key working on every computer (a lost laptop, someone leaving),
  delete it on github.com (**Settings → Developer settings → Fine-grained
  tokens**) and give the others a new one.

### Where the app keeps its copy

* **Mac:** `~/Library/Application Support/org.episcopresenter.planner/github/`
* **Windows:** `%LOCALAPPDATA%\org.episcopresenter.planner\github\`

For EpiscoPresenter, `org.episcopresenter.app` in place of
`org.episcopresenter.planner`. Inside is one folder per repository
(`owner-name`).

## When something is wrong

### ⚠ in the Parish library status, or a gold ⚙ gear

Hover over **⚙ Settings → Parish library: GitHub…** (or click it and
look under the GitHub tab) to read the message.
Either way the app keeps working from this computer's copy and catches up
by itself once the problem is fixed.

* **"could not reach GitHub"**: no internet. Nothing to do; it tries again
  every 15 seconds.
* **"GitHub is busy (rate limit)"**: it tries again shortly by itself.
* **"No key on this computer"**: paste the key on the GitHub tab and
  **Save**.
* **"GitHub did not accept the key: it may have expired"**: see
  [The key has expired](#the-key-has-expired).
* **"GitHub refused the key: it may read the repository but not change
  it"**: on github.com open the key (**Settings → Developer settings →
  Fine-grained tokens**) and set **Repository permissions → Contents** to
  **Read and write**. Nothing needs changing in the app.
* **"Check the repository's name and that the key may read and write its
  contents"** (404 or 403): the repository's name is mistyped, it was
  renamed, or the key wasn't given that repository under **Repository
  access**.

### The key has expired

1. On github.com, make a new key exactly as in [The key](#3-the-key) (or
   open the old one and **Regenerate token**).
2. On each computer: **⚙ Settings → Parish library: GitHub…** → **GitHub**
   tab → paste the new key → **Save**.

Changes made while the key had lapsed were kept on the computer and go up
as soon as the new key is in.

### ⇡ Not sent yet doesn't go away

* Is the computer online? Hover over **⚙ Settings → Parish library…** for
  the reason (see above).
* A file over 50 MB never goes; the status names it. It doesn't hold up
  the rest.
* Leave the planner open with the computer awake until the badge goes.
  Changes on a computer that was shut down or put to sleep first go up
  only once it's back on.

### The service didn't arrive on the presentation computer

1. On the planner's computer: the service is **✓ Ready**, has no
   **⇡ Not sent yet**, and **⚙ Settings → Parish library…** says
   **✓ In step with GitHub**.
2. On the presentation computer: click **⚙ Settings → Parish library:
   GitHub…**; under the GitHub tab it says **✓ In step with GitHub**,
   with the same repository.
3. Give it a minute: services are checked for about once a minute.

With GitHub a service never arrives in part, so the Google Drive steps for
a missing text (moving the *.state.json* file) aren't needed.

### Two people changed the same thing

When two computers change the same file at the same moment, the one that
reaches GitHub first wins, and the Parish library status on the other
computer says which file and where its own version was put: a
`.conflicts` folder inside the app's copy (see
[Where the app keeps its copy](#where-the-app-keeps-its-copy)), in a
folder named by the time. Open the service, compare, and make any change
again by hand.

### Getting back an earlier version

On github.com, open the repository → `services` → the service's folder
(its date and name) → a file → **History**, to see who changed it and when.
To put an older version back, ask whoever looks after the repository; don't
change files on github.com while the apps are running.
