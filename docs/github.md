# The parish library on GitHub (trial)

EpiscoBulletin and EpiscoPresenter can keep the parish library in a private
**GitHub repository** instead of a shared online folder (Google Drive,
Dropbox, OneDrive). The apps talk to GitHub themselves; nobody needs Git, a
command line or GitHub Desktop.

## Why

A shared folder moves files one at a time, in its own order, and never tells
the computer that saved them whether they all arrived. A service's plan can
reach the presentation computer without one of its texts, and then the
service cannot be opened.

GitHub keeps a **history of saves**. Each save goes up as one commit (a
service's plan and all its texts together) and arrives on the other
computers whole, or not at all:

* A computer that cannot fetch part of a save changes nothing and tries
  again a few seconds later. It never has half a service.
* EpiscoBulletin knows when a save has gone: **⇡ Not sent yet** beside a
  service on the Services screen until it is on GitHub, and **⚙ Settings →
  Parish library** says **✓ In step with GitHub** or what is wrong.
* Every earlier version stays in the repository's history (on github.com,
  open the repository → the file → **History**).
* When two computers change the same file at the same moment, the first to
  send wins; the other computer's version is kept beside its copy of the
  library, in `.conflicts/`, and the Parish library status says where.

## Once for the parish (about 10 minutes)

1. Make a free GitHub account for the parish (or use one person's) at
   **github.com**.
2. **New repository** (the ＋ at the top right): name it, for example,
   *stjames-library*; choose **Private**; **Create repository**. Leave it
   empty.
3. Make the key. On github.com, your picture → **Settings → Developer
   settings → Personal access tokens → Fine-grained tokens → Generate new
   token**:
   * Name: *EpiscoPresenter*. Expiration: as long as the parish is
     comfortable with (up to a year; a new one is made the same way).
   * Repository access: **Only select repositories** → the library
     repository.
   * Permissions → Repository permissions → **Contents: Read and write**.
   * **Generate token**, and copy it (it starts `github_pat_`). GitHub shows
     it once.

   Give the key to each computer's user the way you would a password. Each
   person can also make their own key if they have their own GitHub account
   and are added to the repository (**Settings → Collaborators**); the
   commits then carry their name.

## On each computer

**⚙ Settings → Parish library folder…** → the **GitHub** tab:

* **Repository**: `owner/name` (e.g. `stjames/stjames-library`) or its
  github.com address.
* **Key**: paste it. It is kept in the app's settings folder, readable only
  by your user account.
* Your name (EpiscoBulletin), then **Save**.

The first computer fills the empty repository with its library; the others
copy it down (*Copying…* in the Parish library status until done). From then
on each computer checks GitHub every 15 seconds and sends a save a few
seconds after it is finished. Closing (or quitting) EpiscoBulletin while
something saved here has not reached GitHub yet asks first, as with Google
Drive: **Close when uploaded** (it closes by itself once everything is
sent), **Close anyway**, or **Keep open**.

### Moving from Google Drive

On the computer with the most complete library (normally the rector's or
administrator's), check that the top bar says **Uploaded to Drive ✓**, then
choose the GitHub tab and **Save**. The repository is new (empty, or only a
README), so everything in the Google Drive folder (the library, services and
templates) is copied into it, and the Parish library status shows it going
up. Then the other computers: the repository is no longer new, so they copy
it down instead. A computer that already has a file with different contents
takes GitHub's, and keeps its own in `.conflicts/`.

**Save** checks that the key may change the repository (with a real write),
and refuses a key whose Contents permission is only *Read-only*.

## Good to know

* **Pictures and videos** go up too, except files over **50 MB**, which
  stay on the computer they were added on (GitHub refuses large files); the
  Parish library status names them. Keep long videos as web links
  (YouTube) or put them on each presentation computer by hand.
* **"Open on another computer"** marks go through GitHub as well, but at
  most every 90 seconds, so another computer may take up to two minutes to
  see that a service is open.
* The repository's history grows with every save. A few years of a parish's
  services are well within what GitHub allows.
* The copy is kept in the app's local data folder (on macOS
  `~/Library/Application Support/org.episcopresenter.planner/github/`; for
  EpiscoPresenter, `org.episcopresenter.app`). Do not edit files there by
  hand while the app is running, and do not edit the repository on
  github.com.
* **Remove the key from this computer** (in the GitHub tab) signs this
  computer out; the copy stays. To stop a key working everywhere, delete it
  on github.com (Settings → Developer settings → Fine-grained tokens).

## How it works

`src-tauri/src/github.rs`. The repository's files are mirrored in a folder
on the computer, which storage.rs uses as the parish library folder, so the
rest of the app (sync.rs, handoff.rs, inuse.rs) is unchanged. The app uses
GitHub's Git API over HTTPS (refs, commits, trees, blobs), so no Git program
or library is built in.

* **Pull**: when the branch has a new commit, the files whose Git object id
  differs from this computer's are downloaded and checked against their
  ids, all before any is put in place.
* **Push**: files changed here (by size and date, then by object id) go up
  as blobs, then one tree and one commit on top of the last commit seen,
  and the branch is moved without forcing. If another computer's commit
  came first, it is pulled and ours goes on top.
* Nothing is sent while any changed file is less than 3 seconds old, so a
  save that writes a plan and its texts goes as one commit.
