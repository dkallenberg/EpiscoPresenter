# Services from a bulletin, with an AI assistant

If you already have a bulletin (a Word document or a PDF), an AI assistant
such as Claude, ChatGPT or Gemini can turn it into an EpiscoPresenter
service: every prayer, reading and response in the bulletin's own words,
in order, with its music pictures. You give the assistant the bulletin and
an instructions file, and it gives you a service folder to open.

It is a good start, not a finished service. Expect to spend a few minutes
checking it, as you would a bulletin someone else typed.

## 1. Download the instructions

**[Download the instructions (ai-bulletin-to-service.txt)](https://raw.githubusercontent.com/wiki/dkallenberg/EpiscoPresenter/downloads/ai-bulletin-to-service.txt)**

If the link opens the text in your browser instead of downloading it,
right-click it (on a Mac, Control-click) and choose **Download Linked
File** or **Save link as…**. The file tells the assistant how a service is
laid out and how each part of a bulletin becomes slides. Download it again
now and then: it improves as we learn what assistants get wrong.

## 2. Ask the assistant

1. Open an AI assistant. **One that can run code works best**, because it
   can take the music pictures out of the bulletin and hand you a `.zip`.
   For example, use Claude with code execution turned on, or ChatGPT.
2. Attach **both files**: the instructions and the bulletin (`.docx` is
   best; a PDF works too).
3. Type:

   > Follow the instructions in this file to make a service from the
   > attached bulletin.

4. A long service may come in parts. When the assistant stops and asks,
   type **continue**.

If the assistant cannot run code, it gives you each file as text instead.
Save each one under the name it shows, in the folders it shows (for
example `liturgies/03-collect.ewm`), and zip the whole folder up.

## 3. Read its report

At the end the assistant gives a short report under three headings. Read
it before opening the service:

| Heading | What to do |
| --- | --- |
| **Choices** | What it decided for itself, such as the colour. Change any you disagree with in **⚙ Settings → Service settings**. |
| **Typos** | Mistakes it found in *your bulletin* (a misspelt word, a name spelt two ways). Fix them in the bulletin, then ask the assistant to fix them in the service too. |
| **Music not included** | Music pictures it couldn't save. Add them in the Editor, or leave the words on their own. |

## 4. Put the service with your services

1. Unzip the file. You get one folder, named like
   `2026-12-13-requiem-eucharist`.
2. Put that folder in the **`services`** folder of the shared parish
   folder in Google Drive. In a web browser: open the parish folder at
   [drive.google.com](https://drive.google.com), open **services**, and
   drag the folder in. With Google Drive for desktop, drag it into the
   parish folder's `services` folder on your computer.
3. After a minute it appears in **Upcoming** on the Services screen of
   both apps, like any other service.

To look at it before sharing it, use **☰ Services → Open file…** in
EpiscoPlanner and choose the folder's `service.toml`. A service opened
this way isn't on the Services screen and doesn't reach the other
computers until its folder is in `services`.

## 5. Check it

Open it in EpiscoPlanner and go through it with the bulletin beside you:

* **The words:** every item has the bulletin's text. Look out for notes
  like *[Insert … here]*; an assistant that does that has left the job
  unfinished. Ask it to start again and copy every word.
* **Nothing extra:** no time, hymn or prayer that isn't in the bulletin.
  An assistant sometimes fills in a piece from memory when the bulletin
  only names it.
* **The music pictures** show where the bulletin has them: the Sanctus,
  the Lord's Prayer, the Gospel Acclamation, the psalm's antiphon.
* **Hymns** sung from the hymnal show their number. Their words aren't
  in the bulletin, so paste them or replace the hymn from the Library
  (see [Editing items](Editing-Items)).
* **The Bulletin and Script** tabs (see [Bulletin and script](Bulletin-and-Script))
  look like your bulletin.

## When it goes wrong

| What you see | What to do |
| --- | --- |
| Placeholders instead of text | Say: *"Copy every word from the bulletin. No placeholders. Work in parts if it's long."* Or try an assistant that can run code. |
| A hymn called "missing" | It's probably printed as music. Say: *"Look at every picture in the bulletin; the hymn after … is printed as music."* |
| The service shows **⇣ Still arriving** | The plan names a file that isn't in the folder. Check the assistant gave you every file in `liturgies`. |
| It won't open, or says a setting is unknown | The assistant added something the app doesn't accept. Send it the app's message and ask it to fix `service.toml`. |
