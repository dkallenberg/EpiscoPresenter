# Plan: an AI assistant that builds a service

Status: **proposed**. Nothing is built. The *Decisions* marked **to
decide** need an answer before step 3.

A panel in EpiscoBulletin where someone says what they want ("Rite II
Eucharist for the Epiphany, no deacon, Prayer B, Form III"). The assistant
makes the service with the app's own commands, asks for what it still needs,
and carries on until **To do** is empty or only holds what a person has to do.

## What it is like to use

> **You:** We need a service for Epiphany, 10:00. Rite II, no deacon.
>
> **Assistant:** I'll make a Holy Eucharist for Wednesday, January 6, 2027 at
> 10:00, Rite II, no deacon, with the readings for the Epiphany.
> **[Make this service]** **[Change something]**
>
> *Made the service · Added the readings*
>
> **Assistant:** Four things are left. Who is preaching? And which hymns:
> entrance, offertory, closing? Give me titles or numbers; I'll look in your
> library.

* It asks **one or two things at a time**, and accepts "skip that for now".
* Each change is a short line in the chat. Clicking it selects the item.
* **Undo these changes** under each reply puts back all that reply changed.
* The rest of the window works as usual while the panel is open. The
  assistant looks at the service afresh before each reply, so it sees what
  was changed by hand.

## Decisions

| Question | Decision |
| --- | --- |
| Which app | **EpiscoBulletin only.** EpiscoPresenter runs live services and gets no assistant |
| Whose words | **The app's and the parish's, never the assistant's.** It chooses texts by name; it has no action that writes a prayer, a reading or a hymn |
| Hymn words and Bible text | From the parish library or its imported Bible file. Otherwise the assistant says what is missing and opens the existing box to paste it |
| Prayer list | **Not sent.** The assistant is told only whether the list has been checked for this service |
| Without a key, or offline | Everything else works as now. The panel explains how to set it up |
| Who pays | **To decide.** Recommended: each parish's own key to start with (*Connecting it*, below) |
| Which AI service | **To decide.** Recommended: Claude only at first. Every provider would need its own testing, since the whole feature depends on it using the actions reliably |
| Chats kept | **To decide.** Recommended: not kept; a chat ends when the app closes or another service is opened |

## What it can do

The assistant gets a short list of actions, not the app's whole command
list. Each calls the same Rust code as the button that does it today.

| Action | Uses | Notes |
| --- | --- | --- |
| Look at the service | the open service, `todo` | Titles, kinds, citations and what is missing. **Not the texts** |
| Look up a day | `liturgical_info`, `lectionary_propers` | Church-year name, colour, readings |
| List services, templates, parish defaults | `services_list`, `templates_list`, `parish_get` | Regular services and clergy names, so it can offer them |
| Search the library | `library_list` | Titles, numbers and ids only |
| Make a service | `service_create` | **Asks first** (below) |
| Set the details | `set_service_time`, `set_service_details`, `set_service_deacon`, `set_service_bishop` | |
| Set the prayers | `service_set_prayers`, `service_set_eucharistic_prayer` | From the choices the app offers |
| Choose a hymn | `library_fill_cue` | From the library only |
| Name the preacher, an anthem, the prelude or postlude | `sermon_set_preacher`, `anthem_set`, `set_prelude`, `set_postlude` | |
| Say a psalm, or choose its music | `psalm_set_music`, `music_list` | |
| Fill in the readings | `reading_fill` | When the parish has imported a Bible file |
| Add, move or remove an item | `library_add`, `move_cue`, `remove_cue` | Removing **asks first** |
| Open a box for the person | the pop-ups in `todo.js` | For what only a person can do: paste words, pick a picture |

**It has no action for** deleting services, templates or library items;
editing texts; changing the parish library or Parish details; marking a
service Ready; exporting or printing; sign-ins; updates; or the screens. The
limit is in the Rust code, which knows only the actions above, and does not
depend on the assistant following its instructions.

**"Asks first"** means the app stops and shows its own buttons. The
assistant cannot press them or go round them.

## What has to change in the app first

* **To do is worked out in the page.** The items' part is in Rust (`todo` in
  `src-tauri/src/bulletin.rs`), but the parish details, service time,
  announcements link, prelude, postlude and prayer list are added in
  `renderTodo` (`ui/js/control/bulletin.js`). The assistant needs the same
  list, so it moves to one Rust function that both use. (`service_check` does
  not do this: it looks only for missing files.)
* **Undo goes by time.** Changes less than 1.5 seconds apart are one step
  (`undo.rs`). An assistant's changes could run together with someone's
  typing, so its changes need a step of their own for each reply. If a
  person has changed the service since, **Undo these changes** is not
  offered, and the usual Undo still is.
* **Making a service cannot be undone.** `service_create` saves the new
  service and opens it in place of the one that was open, which also clears
  Undo. That is why it asks first. The service it replaces must be saved
  before it goes.
* **A service open on another computer is view only.** `edit_service`
  already refuses changes then; the assistant passes the message on.

## How it is built

* **The conversation runs in Rust**, in a new `src-tauri/src/assistant/`:
  the key never reaches the page, and the page's security policy
  (`connect-src` in `tauri.conf.json`) stays as strict as it is.
* **The loop:** send the conversation and the actions; carry out what the
  reply asks for; send back the results; repeat until it answers in words. A
  limit on the rounds in one reply stops a runaway, and **Stop** ends it at
  once.
* **What an action is given is checked** before it runs: a date, an id that
  exists, a choice the app offers. A wrong one goes back as an error for the
  assistant to put right.
* **Text from the library or a template is information, not instructions.**
  With the short list of actions, a strange text could at worst spoil the
  open service, which Undo puts back.
* **The official Rust SDK** (`anthropic`) needs Rust 1.94.1; the workspace
  says 1.77. GitHub's builds use the newest stable Rust, so they are fine,
  but `rust-version` and the README have to go up. The SDK is in beta, so its
  version is pinned and used from one file only.
* **The model is named in one place**, so that it can be changed.

## Connecting it

**⚙ Settings → Assistant…** has the key, **Test**, **Forget key**, and what
is sent to the AI service. The key is kept as the GitHub key is: a private
file on this computer (`save_private`), never in the parish library, the
logs or a service file.

| | Each parish's own key | A key of ours, through a small server |
| --- | --- | --- |
| Setting up | An account with the AI service, a payment card and a key: the hardest step for a volunteer | Nothing |
| Who pays | The parish, to the AI service | Us, or the parish through us |
| Work for us | A step-by-step guide with pictures | A server to run, sign-ins, limits, billing, support |

The app never ships with a key inside it: anyone could take it out and use it.

Starting with the parish's own key proves the assistant is worth having
before anyone runs a server. The guide has the parish set a **monthly
spending limit**. If a trial shows that setting up a key stops people, the
server is the next thing to build; only the connection changes.

## Privacy

The panel says, before first use, that what is typed goes to an outside
company, and links to that company's terms on keeping it. Sent: what is
typed, the service's titles, date and choices, library titles, and the names
of preachers and clergy. A burial's or marriage's title usually has the
people's names in it, and is sent too. **Not sent:** the prayer list, the texts of the
service (the Prayers of the People may have names woven in), pictures, or
the parish library's files. A person can still type a private matter into the
chat, so the panel says not to.

## Steps

1. **One To do list.** Move it to Rust; the bulletin's To do looks the same.
2. **The actions**, with no AI: the list above as Rust functions with their
   checks, *asks first* and an Undo step for each reply. Tested by scripts
   that play the assistant's part.
3. **The connection**: Settings → Assistant, the key, Test, and the loop,
   tested with recorded replies. No key is needed to run the tests.
4. **The panel** (`ui/js/control/assistant.js`): the chat, the change lines,
   the *asks first* buttons, Stop and Undo. Day and night colours, keyboard
   and screen reader.
5. **Teach and try it.** Write its instructions, then try about 20 requests:
   an ordinary Sunday, a Rite I early service, Ash Wednesday, a burial, a
   vague request, a hymn not in the library, a request to write out a
   copyrighted hymn, a request to delete a service. Record for each whether
   the service is right, how many questions it asked, and **what it cost**.
6. **The guide**, a wiki page: getting a key, setting the limit, what is
   sent, and what to say to it.
7. **A trial** with one or two parishes in a beta, before it is offered to all.

Steps 1 and 2 are useful even if the assistant is never built, and commit us
to no AI service. **After step 5 we decide whether it is good enough to
release.**

## Later, not now

* **Start from a bulletin**: give it a Word or PDF file, using
  `ai-bulletin-to-service.md`. This does copy texts, so it needs its own
  checks against the original.
* Changing a service by voice.
* Suggesting hymns to suit the readings.
* Other AI services.
