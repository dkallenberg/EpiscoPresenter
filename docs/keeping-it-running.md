# Keeping it running

What the person looking after the apps does so that a lost laptop, a lost
key or a mistake doesn't stop them.

## The keys

| What | Where it is | If it is lost |
| --- | --- | --- |
| **Update signing key** (`episcopresenter.key`) and its password | The computer it was made on (`~/.tauri/`), and the repository's Actions secrets, which nobody can read back | Installed apps can never take another update: every computer needs the new version installed by hand |
| **GitHub account** that owns the repository | One person's sign-in | No releases, no changes, no updates |
| **Google Cloud project** (parish library in Google Drive) | The Google account that made it | Sign-ins can't be repaired; a new project, and everyone signs in again |
| **GitHub library key** (parish library on GitHub) | Each computer, until it expires | Make another; nothing else is lost |

Do these once, and tick them off:

- [ ] Put `episcopresenter.key`, `episcopresenter.key.pub` and the key's
      password in **two** places that would not be lost together: for
      example, a password manager, and a USB stick in the parish safe. Never
      in this repository, which is public, or in the parish library folder.
- [ ] Check that a copy is the right one: the `.pub` file must be the same as
      the repository variable `TAURI_SIGNING_PUBLIC_KEY` (**Settings →
      Secrets and variables → Actions → Variables**).
- [ ] Save the GitHub account's recovery codes with them.
- [ ] Give a second person access to the repository (**Settings →
      Collaborators**) and show them **Build installers**. On a personal
      account a collaborator can't change the settings or secrets, so they
      need the recovery codes too, or move the repository to a GitHub
      organization with two owners.
- [ ] Add a second person as **Owner** of the Google Cloud project (**IAM &
      Admin → IAM**).
- [ ] Put a reminder in the calendar a month before the GitHub library key
      expires.

## Backing up the parish library

Google Drive and GitHub keep every computer in step, which is not a backup: a
file deleted on one computer is deleted on all of them. Once a month, and
before Holy Week and Christmas, keep a separate copy:

* **Google Drive:** in drive.google.com, right-click the parish library
  folder → **Download**. A large library comes as several `.zip` files; keep
  them all.
* **GitHub:** on the repository's page, **Code → Download ZIP**. Files over
  50 MB are not on GitHub: copy those from the computer they are on.
* **Any other shared folder:** copy the folder.

Name it by its date, and keep the last few somewhere that isn't the same
account.

## Trying a backup

A backup that has never been opened may not work. Try one now, and once a
year. It takes about 20 minutes.

**Use a spare computer, or a new user account on this one**, never your
usual one. The app adds its own copy of the library to any folder it is
given, which would hide what the backup is missing.

1. On the spare computer or new account, unzip the backup into a new folder
   (several `.zip` files go into the same folder). It should hold
   `services`, `templates`, `library` and `media`, and `parish.json`.
2. Install EpiscoBulletin and open it. When it asks for the parish library,
   choose that folder as an ordinary folder. Don't connect Google Drive or
   GitHub.
3. Check, and write down anything missing:
   - [ ] The Services screen lists the upcoming and past services, with none
         marked **Can't be read**.
   - [ ] A recent service opens, with its pictures.
   - [ ] Its bulletin shows the parish's name, logo and back page, and
         exports to Word.
   - [ ] **Library → ★ Mine** has the parish's hymns and texts.
   - [ ] **⚙ Settings → Slide layouts…** is as the parish has it.
4. Remove the user account, or the folder and the app.

To restore one service or file, copy just that from the backup into the
parish library folder in Google Drive, or upload it to the repository. An
earlier version may be nearer than the backup: Google Drive's trash keeps
deleted files for 30 days, and GitHub keeps every version.

## Changing how services are saved

EpiscoBulletin takes betas and EpiscoPresenter does not, so a service is
often saved by a newer version than the one that shows it. The rules are at
`PLAN_FORMAT` in `crates/episco-core/src/service.rs`. In short: a new
optional setting needs nothing, and is kept by versions that don't know it;
a change an older version would get wrong raises `PLAN_FORMAT`, and older
versions then ask to be updated.

**Versions up to 0.3.2-beta.4 don't follow this:** they refuse a service with
any setting they don't know. Until every computer has 0.3.2-beta.5 or later,
don't release a version that saves new settings.
