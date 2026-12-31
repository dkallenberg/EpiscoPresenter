// Center pane, "Editor" and "Source" tabs: the interactive liturgical block
// editor for the selected cue.
//
// The editor works on a local copy of the cue's document and sends it to the
// master (`update_cue_document`) shortly after each change, so every output
// updates live. Edits to the item that is *on air* are held until the
// operator applies them (unless "Hold" is switched off), so half-typed words
// never reach the sanctuary screen.

import { assetUrl } from "/js/bridge.js";
import { domToLines, linesToDom, setIndent } from "/js/control/richtext.js";
import { refreshGoogleSlides, slideMakerPanel, webVideoPanel } from "/js/control/made.js";
import { saveCueToLibrary } from "/js/control/library.js";
import { undoButtons } from "/js/control/undo.js";
import { lookCards, lookPanel, openServiceSettings } from "/js/control/looks.js";
import { pickMedia, pickMusic } from "/js/control/media.js";
import { HONORIFICS, app, call, debounce, el, reportWarnings, titleCase, toast } from "/js/control/util.js";
import { HYMNALS, isLeaderRole } from "/js/render.js";
import { SIDE_COLORS, psalmSides, verseColor } from "/js/sides.js";

const SEND_DELAY_MS = 350;

const ed = {
  id: null, // cue being edited
  doc: null, // local working copy of its document
  dirty: false, // local changes not yet sent
  held: false, // changes withheld because the cue is on air
  hold: true, // operator preference
  collapsed: new Map(), // cue id → the sections folded away (sectionKey)
  at: null, // the block the operator was last in: the toolbar adds after it
};

let root, sourceArea, sourceStatus;

// ---------- helpers ----------

/** Stable JSON (sorted keys) so key order never causes a false mismatch. */
function canon(v) {
  if (Array.isArray(v)) return `[${v.map(canon).join(",")}]`;
  if (v && typeof v === "object")
    return `{${Object.keys(v)
      // false and empty lists are the same as absent (the app leaves them out)
      .filter((k) => v[k] !== undefined && v[k] !== null && v[k] !== false && !(Array.isArray(v[k]) && v[k].length === 0))
      .sort()
      .map((k) => `${JSON.stringify(k)}:${canon(v[k])}`)
      .join(",")}}`;
  return JSON.stringify(v);
}

const clone = (v) => JSON.parse(JSON.stringify(v));
const cue = () => app.service?.cues.find((c) => c.id === ed.id) ?? null;
const cueIndex = () => app.service?.cues.findIndex((c) => c.id === ed.id) ?? -1;
const isOnAir = () => app.state.active?.cue === cueIndex();
const roleInfo = (role) => app.vocab.roles.find((r) => r.role === role);

function setField(obj, key, value) {
  if (value === "" || value == null) delete obj[key];
  else obj[key] = value;
}

// ---------- sending ----------

const flushSoon = debounce(() => flush(false), SEND_DELAY_MS);

function changed() {
  ed.dirty = true;
  flushSoon();
  renderStatus();
}

/** Sends local changes. `force` applies even to an on-air cue. */
async function flush(force) {
  flushSoon.cancel();
  if (!ed.dirty || !ed.doc) return;
  if (isOnAir() && ed.hold && !force) {
    ed.held = true;
    renderStatus();
    return;
  }
  ed.dirty = false;
  ed.held = false;
  renderStatus();
  await call("update_cue_document", { id: ed.id, document: ed.doc });
}

/** Sends what is still being typed (Undo counts it as the last change). */
export async function flushEdits() {
  await flush(true);
}

/** Shows the selected item again as the service has it now (after Undo),
 *  even while a text row has the focus. */
export function reloadEditor() {
  ed.dirty = ed.held = ed.behind = false;
  if (typing()) document.activeElement.blur();
  load(app.selectedCue(), true);
}

function discardHeld() {
  ed.dirty = ed.held = false;
  load(cue(), true);
}

// ---------- init & sync with the store ----------

export function initEditor() {
  root = document.getElementById("editor");
  sourceArea = document.getElementById("ewm-source");
  sourceStatus = document.getElementById("source-status");

  document.getElementById("btn-source-apply").addEventListener("click", applySource);
  document.getElementById("btn-source-back")?.addEventListener("click", () => document.querySelector('.tabs button[data-tab="editor"]')?.click());
  document.getElementById("btn-source-reload").addEventListener("click", showSource);
  document.querySelector('.tabs button[data-tab="source"]').addEventListener("click", showSource);

  document.addEventListener("keydown", (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      save(e.shiftKey);
    }
  });

  // Changes that arrived while typing are shown once the focus leaves.
  root.addEventListener("focusout", () =>
    setTimeout(() => {
      if (ed.behind && !typing()) {
        ed.behind = false;
        load(app.selectedCue(), false);
      }
    }, 0),
  );
  app.on((what) => {
    if (what === "link") return;
    const c = app.selectedCue();
    if (c?.id !== ed.id) return load(c, true);
    if (what === "service") return load(c, false);
    if (what === "state") {
      // The on-air item may have changed: release or hold pending edits.
      if (ed.held && !isOnAir()) flush(false);
      renderStatus();
      refreshLooks(c);
    }
  });
}

/** True while the focus is in a text field of the editor. */
function typing() {
  const a = document.activeElement;
  // (A tick box is a choice made, not typing.)
  return Boolean(a && root.contains(a) && (a.matches("input:not([type=checkbox]):not([type=radio]), textarea, select") || a.isContentEditable));
}

/** Shows `c` in the editor. Unless `force`, keeps local edits in progress and
 *  skips the rebuild when the service just echoed our own change. */
function load(c, force) {
  if (!c) {
    ed.id = ed.doc = null;
    ed.dirty = ed.held = false;
    root.replaceChildren(el("p.placeholder", {}, app.service ? "Choose a part of the service in the list on the left to edit it." : "Open a service first: ☰ Services."));
    return;
  }
  const incoming = c.content.kind === "liturgy" ? c.content.document : null;
  if (!force && c.id === ed.id) {
    // Never rebuild under the operator's typing: catch up when they leave.
    if (typing()) {
      ed.behind = true;
      return renderStatus();
    }
    refreshLooks(c);
    if (ed.dirty || ed.held) return renderStatus(); // ours is newer
    // The same words, shown the same way: nothing to redraw. (Said or sung
    // changes how an item is shown, not its words.)
    if (incoming && ed.doc && canon(incoming) === canon(ed.doc) && ed.shape === shapeOf(c)) return renderStatus();
    if (!incoming) return renderStatus();
  }
  // Switching away from a cue with unsent edits: send them first.
  if (force && ed.dirty && ed.id && ed.id !== c.id) flush(true);
  if (ed.id !== c.id) ed.at = null;
  ed.id = c.id;
  ed.doc = incoming ? clone(incoming) : null;
  ed.shape = shapeOf(c);
  ed.dirty = ed.held = false;
  render(c);
}

/** How an item is shown, apart from its words: its kind (a Sanctus said or
 *  sung) and a prayer's Sanctus sung. */
const shapeOf = (c) => `${c.category}|${c.overrides?.sanctus_sung ? "sung" : ""}|${(c.overrides?.verses ?? []).join(",")}`;

// ---------- rendering ----------

function render(c) {
  const ro = app.readonly;
  root.classList.toggle("readonly", ro);
  const looks = el("div#look-slot");
  if (c.content.kind === "announcements") {
    root.replaceChildren(header(c), announcementsPanel(c), looks);
  } else {
    root.replaceChildren(
      ...[
        header(c),
        el("div#live-banner.live-banner", { hidden: true }),
        isPrayerBook() ? prayerBookNotice(c) : null,
        versionPanel(c),
        // The cards first: the item's look, its details and its panels;
        // then its words.
        looks,
        metaForm(c),
        c.category === "eucharistic_prayer" ? prayerSanctusPanel(c) : null,
        c.category === "eucharistic_prayer" ? prefaceNote() : null,
        c.category === "psalm" ? psalmPanel(c) : null,
        c.category === "gospel" ? gospelMusicPanel(c) : null,
        ["reading", "gospel"].includes(c.category) ? readingPanel(c) : null,
        c.category === "hymn" ? hymnPanel(c) : null,
        isSanctus(c) ? sanctusPanel(c) : null,
        c.category === "homily" ? sermonPanel(c) : null,
        el("div#shows-slot", {}, showsPanel()),
        ...madePanels(c),
      ].filter(Boolean),
    );
  }
  refreshLooks(c);
  renderStatus();
  root.classList.toggle("ed-locked", c.content.kind === "liturgy" && isPrayerBook());
  if (root.classList.contains("ed-locked")) lockText();
}

/** The Prayer Book's own text (not a parish version): it is shown, not edited.
 *  (Lessons and Carols is built in but not the Prayer Book's: see
 *  `is_prayer_book_text` in crates/episco-core/src/document.rs.) */
const isPrayerBook = () => {
  const base = ed.doc && extraOf(ed.doc, "based_on");
  return Boolean(base && !base.startsWith("occasions/lessons-and-carols-") && !extraOf(ed.doc, "created"));
};

function prayerBookNotice(c) {
  return el(
    "div.bcp-notice",
    {},
    el("span", {}, "📖 This is the Prayer Book's text (BCP), which can't be changed. To change it, make a parish version: it is saved in the Library with today's date, and this service uses it."),
    app.readonly
      ? null
      : el(
          "button.primary",
          {
            onclick: async () => {
              const lib = await call("cue_make_version", { id: c.id });
              if (lib) toast("Parish version made: edit it here. Save to Library keeps your changes; set it as the default in the Library.");
            },
          },
          "Make a parish version to edit",
        ),
  );
}

/** Version ▾: for a Prayer Book text or a parish copy of one, the other
 *  versions this service could use (the traditional Lord's Prayer, the
 *  parish's "St. James" copy …); the same for one of the parish's own
 *  items with versions. Choosing one changes this service only. */
function versionPanel(c) {
  if (c.content.kind !== "liturgy" || c.id === "library-item" || !(extraOf(ed.doc, "based_on") || extraOf(ed.doc, "version_of"))) return null;
  const slot = el("div.version-panel", { hidden: true });
  call("cue_versions", { id: c.id }).then((versions) => {
    if (!versions || versions.length < 2 || !slot.isConnected) return;
    const current = versions.find((v) => v.current);
    const select = el(
      "select",
      {
        disabled: app.readonly,
        onchange: async (e) => {
          const v = versions.find((x) => x.id === e.target.value);
          if (!v) return;
          await flush(true);
          const ok = await call("cue_use_version", { id: c.id, version: v.id });
          if (ok !== undefined) toast(`This service now uses “${v.label}”`);
        },
      },
      current ? null : el("option", { value: "", selected: true }, "This service's own text"),
      versions.map((v) => el("option", { value: v.id, selected: v.current }, v.label)),
    );
    slot.replaceChildren(
      el("label.field", { title: "The versions in the Library. Choosing one changes this service only; the Library's ★ default is what new services use." }, el("span", {}, "Version"), select),
    );
    slot.hidden = false;
  });
  return slot;
}

/** Makes the text and its details read-only (the Prayer Book's text). */
function lockText() {
  for (const n of root.querySelectorAll("#blocks [contenteditable], .meta-form [contenteditable]")) n.contentEditable = "false";
  // (A section can still be folded away.)
  for (const n of root.querySelectorAll("#blocks input, #blocks select, #blocks textarea, #blocks button:not(.sec-toggle), .meta-form input, .meta-form select")) n.disabled = true;
}

/** Made slides get the slide maker, a web video its link; everything else
 *  the block list. */
function madePanels(c) {
  const deck = extraOf(ed.doc, "deck");
  if (extraOf(ed.doc, "web_video") != null) {
    return [webVideoPanel(extraOf(ed.doc, "web_video"), (url) => { setExtra("web_video", url); changed(); })];
  }
  if (extraOf(ed.doc, "slide_maker") !== "true") return [wordsBar(), blockList()];
  return [
    deck
      ? el(
          "div.reading-row",
          {},
          el("span.muted.small", {}, "From Google Slides. "),
          el("button.small", { disabled: app.readonly, onclick: () => refreshGoogleSlides(ed.doc, deck, () => { changed(); render(c); }) }, "↻ Download again"),
        )
      : null,
    slideMakerPanel(c, ed.doc, () => changed()),
  ].filter(Boolean);
}

/** Re-renders the backgrounds & layout panel (cheap; keeps the editor intact). */
function refreshLooks(c) {
  const slot = document.getElementById("look-slot");
  if (!slot || !c) return;
  // The same item: refresh inside the section, keeping it open or closed
  // (and drawing nothing while it is closed).
  const existing = slot.querySelector("details.slides-card");
  if (existing && existing.dataset.cue === c.id) {
    const panel = existing.querySelector(".look-panel");
    if (existing.open) panel.replaceChildren(...lookCards(c));
    else panel.replaceChildren();
    return;
  }
  slot.replaceChildren(lookPanel(c));
}

function header(c) {
  // A Library item edited on its own (libedit.js): saved from the top bar.
  const libraryItem = c.id === "library-item" && !app.service?.plan_path;
  return el(
    "div.ed-head",
    {},
    el("div.ed-title", {}, el("strong#ed-title", {}, c.title)),
    el("span.spacer"),
    app.readonly
      ? el("span.muted", {}, readonlyReason())
      : el(
          "div.ed-actions",
          {},
          ...undoButtons(),
          el(
            "label.toggle.hold-toggle",
            { title: "Hold edits to the on-air item until you apply them" },
            el("input", {
              type: "checkbox",
              checked: ed.hold,
              onchange: (e) => {
                ed.hold = e.target.checked;
                if (!ed.hold) flush(true);
              },
            }),
            "Hold edits while it is on screen",
          ),
          // A Library item edited on its own saves from the top bar.
          c.content.kind === "liturgy" && !libraryItem ? el("button", { onclick: () => save(false), title: "⌘S" }, "Save") : null,
          c.content.kind === "liturgy" && !libraryItem ? el("button", { onclick: () => save(true), title: "⇧⌘S" }, "Save a copy…") : null,
          c.content.kind === "liturgy" && !libraryItem
            ? el("button", {
                title: "Keep a copy of this item in your library to reuse in other services",
                onclick: async () => { await flush(true); await saveCueToLibrary(cue()); },
              }, "Save to Library")
            : null,
        ),
  );
}

function renderStatus() {
  const c = cue();
  if (!c) return;
  const title = document.getElementById("ed-title");
  if (title) title.textContent = c.title;
  const banner = document.getElementById("live-banner");
  if (banner) {
    banner.hidden = !ed.held;
    if (ed.held)
      banner.replaceChildren(
        el("span", {}, "This item is on screen now. Your edits are held and not yet on the screens."),
        el("button.primary", { onclick: () => flush(true) }, "Apply to screens"),
        el("button", { onclick: discardHeld }, "Discard"),
      );
  }
}

// ----- front matter -----

function field(label, input, cls = "") {
  return el(`label.field${cls}`, {}, el("span", {}, label), input);
}

function textInput(key, placeholder) {
  return el("input", {
    value: ed.doc.meta[key] ?? "",
    placeholder: placeholder ?? "",
    disabled: app.readonly,
    oninput: (e) => {
      setField(ed.doc.meta, key, key === "title" ? e.target.value : e.target.value.trim());
      changed();
    },
  });
}

/** A hymn's own title; the item keeps its place's name ("Entrance Hymn")
 *  in the service list once the hymn has a title. */
function hymnTitle(c) {
  const input = textInput("title", "e.g. Lift Up Your Heads");
  const place = c.overrides?.title ?? c.title;
  input.addEventListener("input", () => {
    if (!c.overrides?.title && place) {
      c.overrides = { ...c.overrides, title: place };
      call("set_cue_overrides", { id: c.id, overrides: c.overrides });
    }
  });
  return input;
}

/** The book a hymn comes from (the bulletin prints "Hymn 436", "WLP 787"):
 *  the Hymnal 1982 unless it says, another book by name, or none. */
function hymnalField() {
  const now = (extraOf(ed.doc, "hymnal") ?? "").trim();
  const known = !now || now.toLowerCase() === "none" || HYMNALS.some(([k]) => k === now.toLowerCase());
  const other = el("input", {
    value: known ? "" : now,
    placeholder: "The book's name",
    hidden: known,
    disabled: app.readonly,
    oninput: () => {
      setExtra("hymnal", other.value.trim() || null);
      changed();
    },
  });
  const pick = el(
    "select",
    {
      disabled: app.readonly,
      title: "The book the hymn's number is in. The bulletin prints Hymn 436 for the Hymnal 1982, WLP 787 for Wonder, Love, and Praise, and so on; a song from no book has no number.",
      onchange: () => {
        other.hidden = pick.value !== "other";
        if (pick.value === "other") return other.focus();
        setExtra("hymnal", pick.value === "h82" ? null : pick.value);
        changed();
      },
    },
    HYMNALS.map(([k, name]) => el("option", { value: k, selected: k === (now.toLowerCase() || "h82") }, name)),
    el("option", { value: "other", selected: !known }, "Another book…"),
    el("option", { value: "none", selected: now.toLowerCase() === "none" }, "Not from a book"),
  );
  return el("div.hymnal-pick", {}, pick, other);
}

function select(options, value, onchange) {
  return el(
    "select",
    { disabled: app.readonly, onchange: (e) => onchange(e.target.value) },
    options.map(([v, label]) => el("option", { value: v, selected: v === (value ?? "") }, label)),
  );
}

/** An anthem's own title and composer (its slide is made from them); the
 *  item keeps its name in the service ("Offertory Anthem"). */
function anthemFields(c) {
  const composer = extraOf(ed.doc, "composer") ?? "";
  const title = el("input", { value: ed.doc.meta.title ?? "", placeholder: "e.g. Ave verum corpus", disabled: app.readonly });
  const by = el("input", { value: composer, placeholder: "e.g. W. A. Mozart, arr. by …", disabled: app.readonly });
  const save = async () => {
    await flush(true);
    await call("anthem_set", { id: c.id, title: title.value, composer: by.value });
  };
  title.addEventListener("change", save);
  by.addEventListener("change", save);
  return [field(`Anthem title${c.title !== ed.doc.meta.title ? ` · ${c.title}` : ""}`, title, ".wide"), field("Composer (and arranger)", by, ".wide")];
}

/** Why the Editor is read-only: the live-stream computer follows the
 *  sanctuary computer; in the planner, the service is open elsewhere. */
function readonlyReason() {
  if (app.snap?.link?.role === "slave") return "Read-only: this computer follows the sanctuary computer";
  return "View only: this service is open on another computer (Take over, at the top, to change it)";
}

/** The form's More… section stays as the operator left it. */
let metaMoreOpen = false;

function metaForm(c) {
  const m = ed.doc.meta;
  const v = app.vocab;
  const type = m.type ?? "prayer";
  // A hymn's title is the hymn's own ("Lift Up Your Heads"); the cue keeps
  // its place in the service ("Entrance Hymn").
  const fields =
    type === "hymn" && !isSanctus(c)
      ? [field(`Hymn title${c.title !== m.title ? ` · ${c.title}` : ""}`, hymnTitle(c), ".wide")]
      : type === "anthem"
        ? anthemFields(c)
        : [field("Title", textInput("title", "Title"), ".wide")];
  if (["reading", "psalm", "gospel", "collect", "other"].includes(type)) fields.push(field("Citation", textInput("citation", "e.g. Joshua 24:1-3a")));
  if (type === "hymn") fields.push(field("Book", hymnalField()), field("Hymn #", textInput("hymn_number", "e.g. 436")), field("Tune", textInput("tune")));
  // Less used: the kind of item, its season and colour, the file itself.
  const more = [
    field(
      "Type",
      select(
        v.categories.map((x) => [x.key, titleCase(x.key)]),
        type,
        (val) => {
          setField(m, "type", val);
          changed();
          // Show the fields that apply to the new type.
          document.querySelector(".meta-form").replaceWith(metaForm(cue()));
        },
      ),
    ),
    field(
      "Season",
      select([["", "—"], ...v.seasons.map((s) => [s.key, s.label])], m.season, (val) => {
        setField(m, "season", val);
        changed();
      }),
    ),
    field(
      "Colour",
      select([["", "Auto (season / service)"], ...v.colors.map((x) => [x.key, x.key])], m.color, (val) => {
        setField(m, "color", val);
        changed();
      }),
    ),
  ];

  // Plan-level overrides live on the cue, not in the .ewm file.
  const o = c.overrides ?? {};
  const setOverride = debounce((patch) => call("set_cue_overrides", { id: c.id, overrides: { ...o, ...patch } }), SEND_DELAY_MS);
  const planRow = el(
    "div.plan-row",
    {},
    field(
      "Name in the service list",
      el("input", {
        // A hymn shows the name it has in the list ("Entrance Hymn").
        value: o.title ?? (c.category === "hymn" ? c.title : ""),
        placeholder: "Same as the title",
        disabled: app.readonly,
        oninput: (e) => setOverride({ title: e.target.value.trim() || undefined }),
      }),
    ),
    // A hymn's place can take a choir anthem instead ("Offertory Anthem").
    c.category === "hymn" && !isSanctus(c)
      ? el(
          "button.small",
          {
            disabled: app.readonly,
            title: "Sing a choir anthem here instead: the item becomes an anthem (e.g. Offertory Hymn → Offertory Anthem), waiting for its title and composer",
            onclick: async () => {
              await flush(true);
              if ((await call("hymn_to_anthem", { id: c.id })) !== undefined) toast("Now an anthem: add its title and composer. Undo brings the hymn back.");
            },
          },
          "Make it an anthem",
        )
      : null,
    // (The Sanctus says "Said" or "Sung" in its own panel instead.)
    o.category && !isSanctus(c)
      ? el(
          "span.note",
          {},
          `Service plan sets type: ${titleCase(o.category)} `,
          el("button.link", { disabled: app.readonly, onclick: () => setOverride.flush({ category: undefined }) }, "use file’s type"),
        )
      : null,
  );
  const advanced = el(
    "details.meta-more",
    { open: metaMoreOpen, ontoggle: (e) => (metaMoreOpen = e.target.open) },
    el("summary", {}, "More…", el("span.muted.small", {}, ` · type (${titleCase(type)}), season, colour, the file`)),
    el("div.meta-grid", {}, more),
    el(
      "div.plan-row",
      {},
      el("span.note.muted", {}, `Live-stream caption: “${c.caption}”`),
      el(
        "button.small",
        { title: "Edit the item's .ewm file directly (for experienced users)", onclick: () => document.querySelector('.tabs button[data-tab="source"]')?.click() },
        "Edit the file (.ewm)…",
      ),
    ),
  );
  // A hymn's verses sung sit with its title and number.
  return el("div.meta-form", {}, el("div.meta-grid", {}, fields), c.category === "hymn" ? versesSung(c) : null, planRow, ["reading", "gospel"].includes(c.category) ? slideTextToggle() : null, advanced);
}

// ----- psalm layout -----

const extraOf = (doc, key) => doc.meta.extra?.find(([k]) => k === key)?.[1];
const isPsalm = () => (ed.doc?.meta.type ?? "") === "psalm";
const isAntiphonHeading = (b) => b.kind === "heading" && /^antiphon$/i.test(b.text ?? "");
const isHymn = () => (ed.doc?.meta.type ?? "") === "hymn";
/** The parts of a song a hymn's rows can be. */
const HYMN_PARTS = ["Refrain", "Chorus", "Antiphon", "Bridge", "Intro", "Outro", "Cantor", "Choir", "Call", "All", "Men", "Women", "This Side", "That Side", "Left Side", "Right Side"];
/** A hymn's role choices: Verse 1 … one past its last verse, then the other parts. */
function hymnRoles() {
  const last = Math.max(0, ...ed.doc.blocks.map((b) => (b.kind === "paragraph" && /^\d+$/.test(b.role ?? "") ? Number(b.role) : 0)));
  const verses = Array.from({ length: last + 1 }, (_, k) => [String(k + 1), `Verse ${k + 1}`]);
  return [...verses, ...HYMN_PARTS.map((p) => [p, p])];
}
const isVerse = (b) => b.kind === "paragraph" && /^\d/.test(b.role ?? "");
const spansOf = (b) => (b.lines ?? []).flat().filter((x) => !["", "*"].includes(x.text.trim()));
const isPeopleVerse = (b) => spansOf(b).length > 0 && spansOf(b).every((x) => x.bold);

function setExtra(key, value) {
  const m = ed.doc.meta;
  m.extra = (m.extra ?? []).filter(([k]) => k !== key);
  if (value) m.extra.push([key, value]);
}

/** The words of the first antiphon (lines joined by " / "). */
function firstAntiphonText() {
  const b = ed.doc.blocks.find((x) => x.kind === "paragraph" && /^antiphon$/i.test(x.role ?? ""));
  return b ? b.lines.map((l) => l.map((x) => x.text).join("")).join(" / ") : extraOf(ed.doc, "antiphon") ?? "";
}

/** A small image chooser row: thumbnail, Choose…, Remove. */
function imageField(label, src, onPick, hint, music = null) {
  const img = el("img.score-thumb", { alt: "" });
  img.hidden = !src;
  if (src) img.src = assetUrl(cue(), src);
  img.onerror = () => (img.hidden = true);
  return el(
    "div.image-field",
    {},
    el("span.image-field-label", {}, label),
    img,
    src ? null : el("span.muted.small", {}, hint),
    app.readonly
      ? null
      : el("button.small", {
          onclick: async () => {
            const relativeTo = cue()?.content.source ?? null;
            // Music lines come from their own folder (music › Antiphon …).
            const path = music ? await pickMusic(music, { relativeTo }) : await pickMedia({ kind: "image", relativeTo });
            if (path) onPick(path);
          },
        }, src ? "Change…" : "Choose…"),
    src && !app.readonly ? el("button.small", { onclick: () => onPick(null) }, "Remove") : null,
  );
}

/** Antiphon, its music, the stream's musical setting, verses per slide;
 *  Apply rebuilds the slides. */
function psalmPanel(c) {
  const verses = ed.doc.blocks.filter(isVerse).length;
  const placedNow = extraOf(ed.doc, "antiphon_placed") === "true";
  const antiphon = el("input", { value: firstAntiphonText(), placeholder: "Antiphon (sung by all), or leave empty", disabled: app.readonly });
  const every = el(
    "select",
    { disabled: app.readonly },
    [["placed", "Where placed"], [0, "Start & end"], [2, "+ every 2 verses"], [3, "+ every 3 verses"], [4, "+ every 4 verses"], [6, "+ every 6 verses"]].map(([v, l]) =>
      el("option", { value: v, selected: placedNow ? v === "placed" : String(v) === (extraOf(ed.doc, "antiphon_every") ?? "0") }, l),
    ),
  );
  const per = el(
    "select",
    { disabled: app.readonly },
    [1, 2, 3, 4].map((n) => el("option", { value: n, selected: String(n) === (extraOf(ed.doc, "verses_per_slide") ?? "2") }, `${n} verse${n > 1 ? "s" : ""} per slide`)),
  );
  const paste = el("textarea.psalm-paste", {
    placeholder: verses
      ? "To replace the verses, paste the psalm here (lines starting 1, 2, 3 …)."
      : "Paste the psalm's verses here, e.g. copied from the lectionary page:\n1 To you I lift up my eyes, *\n    to you enthroned in the heavens.\n2 As the eyes of servants …",
    disabled: app.readonly,
  });
  const apply = async () => {
    await flush(true);
    const placed = every.value === "placed";
    const n = await call("psalm_arrange", {
      id: c.id,
      options: {
        antiphon: antiphon.value.trim() || null,
        antiphon_every: placed ? 0 : Number(every.value),
        placed,
        verses_per_slide: Number(per.value),
      },
      versesText: paste.value.trim() || null,
    });
    if (n) toast(`Arranged ${n} verses`);
  };

  // Who says the verses: the choir and the people (the people's in bold),
  // or the two sides of the church, each side's verses in its colour.
  const sides = psalmSides(ed.doc);
  const redraw = () => {
    changed();
    document.querySelector(".psalm-section")?.replaceWith(psalmPanel(cue()));
    renderBlocks();
  };
  const setSides = (key, value) => {
    setExtra(key, value);
    if (key === "sides" && !value) {
      setExtra("right_color", null);
      setExtra("left_color", null);
    }
    redraw();
  };
  const said = select(
    [["", "The choir and the people"], ["right", "Side to side, right side first"], ["left", "Side to side, left side first"]],
    sides?.first ?? "",
    (v) => setSides("sides", v || null),
  );
  const colorSel = (key, value) => {
    const sel = select(SIDE_COLORS.map(([n]) => [n, n[0].toUpperCase() + n.slice(1)]), value, (v) => setSides(key, v));
    sel.className = "side-color";
    sel.style.color = SIDE_COLORS.find(([n]) => n === value)?.[1] ?? "";
    for (const o of sel.options) o.style.color = SIDE_COLORS.find(([n]) => n === o.value)?.[1] ?? "";
    return sel;
  };
  const sidesRow = el(
    "div.psalm-panel.psalm-sides",
    {},
    field("Verses said by", said),
    sides ? field("Right side’s colour", colorSel("right_color", sides.right)) : null,
    sides ? field("Left side’s colour", colorSel("left_color", sides.left)) : null,
  );

  const images = ed.doc.blocks.filter((b) => b.kind === "image");
  const antiphonSrc = images.find((b) => b.src)?.src ?? "";
  const setAntiphonMusic = (path) => {
    const blocks = ed.doc.blocks;
    if (images.length) {
      // Every copy of the antiphon shows the same music line.
      for (const b of images) if (!b.src || b.src === antiphonSrc) b.src = path ?? "";
      if (!path) ed.doc.blocks = blocks.filter((b) => !(b.kind === "image" && !b.src));
    } else if (path) {
      for (let i = blocks.length - 1; i >= 0; i--) {
        if (isAntiphonHeading(blocks[i])) blocks.splice(i + 1, 0, { kind: "image", alt: "Antiphon", src: path });
      }
      if (!blocks.some(isAntiphonHeading)) toast("Add an antiphon first (type it above and Apply, or use ♫ Antiphon).", "warn");
    }
    changed();
    document.querySelector(".psalm-section")?.replaceWith(psalmPanel(cue()));
    renderBlocks();
  };
  const setting = extraOf(ed.doc, "setting_image") ?? "";
  const setSetting = (path) => {
    setExtra("setting_image", path);
    changed();
    document.querySelector(".psalm-section")?.replaceWith(psalmPanel(cue()));
  };

  return el(
    "details.section.psalm-section",
    { open: true },
    el(
      "summary",
      {},
      "Psalm layout",
      el("span.muted.small", {}, verses ? ` · ${verses} verses` : " · no verses yet"),
    ),
    verses ? null : el("p.warn-note", {}, "This psalm has no verses yet. Paste them below and click Apply."),
    el(
      "div.psalm-images",
      {},
      imageField("Antiphon music", antiphonSrc, setAntiphonMusic, "The antiphon's music line: in the bulletin and script, and on both screens (the sanctuary shows the words under it).", "antiphon"),
      imageField("Musical setting", setting, setSetting, "The setting the verses are sung to: in the bulletin and script, and on the stream between the title box and the text bar.", "setting"),
    ),
    paste,
    el(
      "div.psalm-panel",
      {},
      field("Antiphon words", antiphon),
      field("Antiphon", every),
      field("Slides", per),
      el("button.primary", { disabled: app.readonly, onclick: apply }, "Apply"),
    ),
    el(
      "p.muted.small",
      {},
      "Apply rebuilds the slides from the verses, keeping who sings each verse. Or place antiphons by hand: ♫ Antiphon between verses copies the first antiphon there. ",
      sides
        ? "Choose Right Side or Left Side beside each verse: each side’s verses are in its colour on the screens and in the bulletin, which says “We will pray the Psalm antiphonally…”."
        : "Choose Choir or People beside each verse; the people’s verses are bold.",
    ),
    sidesRow,
  );
}

// ----- the Sanctus -----

const isSanctus = (c) => /sanctus/i.test(c.title) || /sanctus/.test(extraOf(ed.doc, "based_on") ?? "");

/** Said (by all, in bold, on a prayer's layout) or sung (as a hymn), and
 *  which words: the Prayer Book's in either rite, or a hymnal setting from
 *  the Library (e.g. S 125, imported like a hymn: Use for Sanctus). */
function sanctusPanel(c) {
  const sung = c.category === "hymn";
  const how = (category) => call("set_cue_overrides", { id: c.id, overrides: { ...c.overrides, category } });
  const words = (id) => call("library_fill_cue", { id, cue: c.id });
  const bcp = extraOf(ed.doc, "based_on");
  const choice = (label, on, onclick, title) => el(`button.small${on ? ".active" : ""}`, { disabled: app.readonly, onclick, title }, label);
  return el(
    "div.section.reading-panel.sanctus-panel",
    {},
    el("div.reading-row", {},
      el("strong", {}, "Sanctus"),
      el("div.seg", {},
        choice("Said", !sung, () => how("acclamation"), "Said by all: the people's words in bold, laid out like a prayer"),
        choice("Sung", sung, () => how(null), "Sung: shown as a hymn (words on black in the sanctuary, the hymn panel on the stream)"),
      ),
      el("span.muted.small", {}, "Words:"),
      el("div.seg", {},
        choice("Rite II (BCP 362)", bcp === "sanctus", () => words("builtin:sanctus")),
        choice("Rite I (BCP 334)", bcp === "rite1/sanctus", () => words("builtin:rite1/sanctus")),
        choice(
          "A hymnal setting…",
          !bcp,
          () => document.querySelector('.tabs button[data-tab="library"]')?.click(),
          "Import the setting's words like a hymn (Library → ＋ New… → Import hymns from files…, e.g. “S 125 Sanctus.txt”), select it there and click “Use for Sanctus”",
        ),
      ),
    ),
  );
}

/** A whole Eucharistic Prayer: its Sanctus said (the people's part, as
 *  printed) or sung (that slide shown as a hymn, a slide of its own). */
function prayerSanctusPanel(c) {
  // Any line that begins "Holy, holy, holy" (whoever it is marked for), as
  // the slides find it (service.rs, sanctus_at).
  const holy = (line) => /^\W*holy\W+holy\W+holy\b/i.test(line.map((s) => s.text).join("").trim());
  const has = ed.doc.blocks.some((b) => b.kind === "paragraph" && b.role !== "Rubric" && b.lines.some(holy));
  if (!has) return null;
  const sung = Boolean(c.overrides?.sanctus_sung);
  const set = (on) => call("set_cue_overrides", { id: c.id, overrides: { ...c.overrides, sanctus_sung: on } });
  const choice = (label, on, value, title) => el(`button.small${on ? ".active" : ""}`, { disabled: app.readonly, onclick: () => set(value), title }, label);
  return el(
    "div.section.reading-panel.sanctus-panel",
    {},
    el(
      "div.reading-row",
      {},
      el("strong", {}, "Sanctus"),
      el(
        "div.seg",
        {},
        choice("Said", !sung, false, "Said by all: the people's part in bold, as the rest of the prayer"),
        choice("Sung", sung, true, "Sung: the Sanctus slide is shown as a hymn (words on black in the sanctuary, the hymn panel on the stream)"),
      ),
      el("span.muted.small", {}, "Holy, holy, holy … within this prayer"),
    ),
  );
}

// ----- the Proper Preface -----

/** Eucharistic Prayers A, B, I and II: which Proper Preface is said after
 *  the rubric (it is added on the slides, bulletin and script, not to the
 *  prayer's own text), and where to change it. */
function prefaceNote() {
  const has = ed.doc.blocks.some((b) => b.kind === "paragraph" && b.role === "Rubric" && /Proper Preface/.test(b.lines.flat().map((s) => s.text).join("")));
  // A parish's own prayer without the place marked: say how to mark it.
  if (!has && !extraOf(ed.doc, "based_on")) {
    return el("p.muted.small.preface-note", {}, "No place for the Proper Preface in this prayer. To have one, add a rubric (Rubric) line “Here a Proper Preface is sung or said” where it goes.");
  }
  if (!has) return null;
  const used = app.service?.preface_used;
  return el(
    "p.muted.small.preface-note",
    {},
    used ? `Proper Preface: ${used}${app.service?.preface ? "" : " (as appointed for the day)"}. It is said after the rubric below, on the slides and in the bulletin and script. ` : "No Proper Preface for this service. ",
    el("button.link", { onclick: () => openServiceSettings("texts") }, "Change it in Service settings"),
  );
}

// ----- hymn words -----

/** A hymn's words, pasted from the parish's licensed source (the app ships
 *  no hymn texts), with its credits and licence notice. */
// ----- music with its words: where each is shown -----

const PLACES = [
  ["bulletin", "Bulletin"],
  ["script", "Script"],
  ["sanctuary", "Sanctuary"],
  ["stream", "Stream"],
];
/** The usual rule: the printed pages have the music, the sanctuary the
 *  words, the stream both (crates/episco-core/src/shows.rs). */
const SHOWS_USUAL = { music_on: ["bulletin", "script", "stream"], words_on: ["sanctuary", "stream"] };

function showsOn(key) {
  const v = extraOf(ed.doc, key);
  if (v == null) return SHOWS_USUAL[key];
  return v.split(",").map((x) => x.trim().toLowerCase()).filter((x) => PLACES.some(([k]) => k === x));
}

function setShowsOn(key, list) {
  const usual = SHOWS_USUAL[key];
  const same = list.length === usual.length && usual.every((x) => list.includes(x));
  const ordered = PLACES.map(([k]) => k).filter((k) => list.includes(k));
  setExtra(key, same ? null : ordered.length ? ordered.join(", ") : "none");
}

/** For an item with music that includes its words: where the music and
 *  where the words are shown (the usual rule, or the item's own). */
function showsPanel() {
  if (!ed.doc?.blocks.some((b) => b.kind === "image" && b.words)) return null;
  const own = extraOf(ed.doc, "music_on") != null || extraOf(ed.doc, "words_on") != null;
  const row = (key, label) =>
    el(
      "tr",
      {},
      el("th", {}, label),
      PLACES.map(([place, name]) =>
        el(
          "td",
          {},
          el("input", {
            type: "checkbox",
            title: `${label} in the ${name.toLowerCase()}`,
            checked: showsOn(key).includes(place),
            disabled: app.readonly,
            onchange: (e) => {
              const list = showsOn(key).filter((x) => x !== place);
              if (e.target.checked) list.push(place);
              setShowsOn(key, list);
              changed();
              refreshShows();
            },
          }),
        ),
      ),
    );
  return el(
    "details.section.reading-panel.shows-panel",
    { open: own },
    el("summary", {}, "Where it shows", el("span.muted.small", {}, own ? " · this item's own choice" : " · the usual: music printed, words on the sanctuary, both on the stream")),
    el(
      "table.shows-grid",
      {},
      el("thead", {}, el("tr", {}, el("th"), PLACES.map(([, name]) => el("th", {}, name)))),
      el("tbody", {}, row("music_on", "Music"), row("words_on", "Words")),
    ),
    el(
      "div.reading-row",
      {},
      el("span.muted.small", {}, "For music marked “includes the words after it”: the words are the text after it on its slide."),
      own && !app.readonly
        ? el("button.small", {
            onclick: () => {
              setExtra("music_on", null);
              setExtra("words_on", null);
              changed();
              refreshShows();
            },
          }, "Back to the usual")
        : null,
    ),
  );
}

function refreshShows() {
  const slot = document.getElementById("shows-slot");
  if (slot) slot.replaceChildren(...[showsPanel()].filter(Boolean));
}

/** Which verses are sung in this service (the others are left out of the
 *  slides, bulletin and script; the bulletin's line says "vs. 1–3 & 5"). */
function versesSung(c) {
  const all = [...new Set(ed.doc.blocks.filter((b) => b.kind === "paragraph" && /^\d+$/.test((b.role ?? "").trim())).map((b) => Number(b.role)))].sort((a, b) => a - b);
  if (all.length < 2) return null;
  const sung = new Set(c.overrides?.verses ?? all);
  const save = () => {
    const list = all.filter((n) => sung.has(n));
    if (!list.length) return toast("At least one verse is sung.", "warn");
    call("set_cue_overrides", { id: c.id, overrides: { ...c.overrides, verses: list.length === all.length ? null : list } });
  };
  return el(
    "div.verses-sung",
    { title: "Untick a verse that is not sung: it is left out of the slides, the bulletin and the script (its words stay in the hymn)." },
    el("span.image-field-label", {}, "Verses sung"),
    all.map((n) =>
      el(
        "label.check",
        {},
        el("input", {
          type: "checkbox",
          checked: sung.has(n),
          disabled: app.readonly,
          onchange: (e) => {
            if (e.target.checked) sung.add(n);
            else sung.delete(n);
            save();
          },
        }),
        el("span", {}, String(n)),
      ),
    ),
    c.overrides?.verses ? el("button.link.small", { disabled: app.readonly, onclick: () => call("set_cue_overrides", { id: c.id, overrides: { ...c.overrides, verses: null } }) }, "All") : null,
  );
}

/** The hymn whose Hymn words section is open (kept across redraws). */
let hymnOpen = null;

function hymnPanel(c) {
  const stanzas = ed.doc.blocks.filter((b) => b.kind === "paragraph" && b.role !== "Rubric").length;
  const credit = (key, label, placeholder) =>
    field(
      label,
      el("input", {
        value: extraOf(ed.doc, key) ?? "",
        placeholder,
        disabled: app.readonly,
        oninput: (e) => {
          setExtra(key, e.target.value.trim());
          changed();
        },
      }),
    );
  const paste = el("textarea", {
    placeholder:
      "Paste the hymn's words here, from your licensed source (hymnal PDF, OneLicense, CCLI …).\n1 First stanza…\n\nRefrain:\n…\n\n2 Second stanza…\n\nNumbered stanzas, a “Refrain:” and blank lines between stanzas are recognised; Words:/Music: lines and copyright notices fill the credits.",
    disabled: app.readonly,
  });
  const repeat = el("input", { type: "checkbox", disabled: app.readonly });
  const apply = async () => {
    if (!paste.value.trim()) return toast("Paste the words first.", "warn");
    await flush(true);
    const n = await call("hymn_set_text", {
      id: c.id,
      text: paste.value,
      options: { refrain_after_each: repeat.checked, max_lines: 8 },
    });
    if (n) toast(`Hymn laid out on ${n} slide${n === 1 ? "" : "s"}`);
  };
  return el(
    "details.section.reading-panel.hymn-panel",
    // Open while empty; otherwise as the operator left it for this item.
    { open: stanzas <= 1 || hymnOpen === c.id, ontoggle: (e) => (hymnOpen = e.target.open ? c.id : null) },
    el("summary", {}, "Hymn words", el("span.muted.small", {}, stanzas > 1 ? ` · ${stanzas} stanzas` : " · not entered yet")),
    stanzas <= 1
      ? el(
          "p.empty-hint",
          {},
          "No hymn chosen yet. Paste its words below, or choose one in the ",
          el("button.link", { onclick: () => document.querySelector('.tabs button[data-tab="library"]')?.click() }, "Library"),
          ` and click “Use for ${c.title}”.`,
        )
      : null,
    imageField(
      "Picture of the hymn",
      extraOf(ed.doc, "hymn_image") ?? null,
      (path) => {
        setExtra("hymn_image", path);
        changed();
        render(c);
      },
      "Its music and words in one picture: printed in the bulletin (Full text) and the script in place of the words. The screens show the words.",
      "hymn",
    ),
    paste,
    el(
      "div.reading-row",
      {},
      el("label.toggle", {}, repeat, "Repeat the refrain after every stanza"),
      el("button.primary", { disabled: app.readonly, onclick: apply }, "Apply"),
    ),
    el(
      "div.reading-row",
      {},
      credit("words", "Words", "Author, translator"),
      credit("music", "Music", "Tune, composer"),
      credit("license", "Licence notice", "e.g. Reprinted under OneLicense #A-…"),
    ),
    el(
      "p.muted.small",
      {},
      "Hymn texts are mostly under copyright, so the app does not include the Hymnal 1982. Use words your parish is licensed to project. To bring in many at once: Library → ＋ New… → Import hymns from files… (text files named like “436 Lift Up Your Heads.txt”).",
    ),
  );
}

// ----- the music before the Gospel -----

/** The music line sung before the Gospel (a picture from the media
 *  library). Its slide comes first: music, the announcement, the title, the
 *  text, the response. */
function gospelMusicPanel(c) {
  const blocks = ed.doc.blocks;
  const h = blocks.findIndex((b) => b.kind === "heading" && b.text === "Gospel Acclamation");
  const img = h >= 0 ? blocks.slice(h + 1).find((b) => b.kind === "image") : null;
  const set = async (path) => {
    await flush(true);
    const ok = await call("gospel_set_music", { id: c.id, src: path, alt: "Gospel Acclamation" });
    if (ok !== undefined) toast(path ? "Music added before the Gospel" : "Music removed");
  };
  return el(
    "details.section.reading-panel.gospel-music",
    { open: true },
    el("summary", {}, "Music before the Gospel", el("span.muted.small", {}, img ? " · on the first slide" : " · none")),
    imageField("Music line", img?.src ?? null, set, "A picture of the Alleluia or Gospel Acclamation, from the music › Gospel Acclamation folder. The one you choose is used for new services too.", "gospel"),
    el(
      "div.reading-row",
      {},
      el(
        "button.small",
        { disabled: app.readonly, title: "Music (if any), the announcement, the title slide, the text, the response", onclick: () => set(img?.src ?? null) },
        "Put the slides in order",
      ),
    ),
  );
}

// ----- the sermon -----


/** The preacher: title ("The Very Rev."), name and position, or one of the
 *  parish's clergy (Parish details). Shown on the slide, bulletin and script. */
function sermonPanel(c) {
  const input = (key, placeholder, props = {}) =>
    el("input", { value: extraOf(ed.doc, key) ?? "", placeholder, disabled: app.readonly, oninput: () => update(), ...props });
  const listId = "honorifics";
  const honorific = input("preacher_honorific", "The Rev.", { list: listId, className: "honorific" });
  const name = input("preacher", "e.g. Jane Doe");
  const job = input("preacher_title", "e.g. Rector");
  const who = el("select", { disabled: app.readonly, onchange: () => pick() }, el("option", { value: "" }, "Choose…"), el("option", { value: "other" }, "Someone else"));
  // The parish's preachers (Parish details → Staff & preachers).
  let preachers = [];
  const full = (p) => [p?.honorific, p?.name].filter((x) => x?.trim()).join(" ");
  call("parish_get").then((p) => {
    preachers = (p?.staff ?? []).filter((m) => m.preaches !== false && m.name?.trim());
    who.replaceChildren(
      el("option", { value: "" }, preachers.length ? "Choose…" : "Choose… (add preachers in Parish details)"),
      ...preachers.map((m, i) => el("option", { value: String(i) }, [full(m), m.title].filter(Boolean).join(", "))),
      el("option", { value: "other" }, "Someone else"),
    );
    const now = preachers.findIndex((m) => m.name.trim() === name.value.trim());
    who.value = now >= 0 ? String(now) : name.value ? "other" : "";
  });
  const pick = () => {
    const k = who.value;
    const m = preachers[Number(k)];
    if (k !== "" && k !== "other" && m) {
      honorific.value = m.honorific ?? "";
      name.value = m.name ?? "";
      job.value = m.title ?? "";
      update();
    } else if (k === "other") {
      honorific.value = name.value = job.value = "";
      update();
      name.focus();
    }
  };
  const update = () => {
    setExtra("preacher_honorific", honorific.value.trim());
    setExtra("preacher", name.value.trim());
    setExtra("preacher_title", job.value.trim());
    // The slide: "The Very Rev. Jane Doe", then the position.
    const line = (text) => [{ text, bold: false, italic: false }];
    const person = [honorific.value.trim(), name.value.trim()].filter(Boolean).join(" ");
    const lines = [person ? line(person) : null, job.value.trim() ? line(job.value.trim()) : null].filter(Boolean);
    const blocks = ed.doc.blocks;
    const i = blocks.findIndex((b) => b.kind === "paragraph" && !b.role);
    const para = { kind: "paragraph", lines: lines.length ? lines : [line("")] };
    if (i >= 0) blocks[i] = { ...blocks[i], lines: para.lines };
    else blocks.splice(blocks.findIndex((b) => b.kind === "heading") + 1, 0, para);
    renderBlocks();
    changed();
  };
  return el(
    "details.section.reading-panel.sermon-panel",
    { open: true },
    el("summary", {}, "The preacher", el("span.muted.small", {}, name.value ? ` · ${[honorific.value, name.value].filter(Boolean).join(" ")}` : " · not chosen")),
    el("datalist", { id: listId }, HONORIFICS.map((h) => el("option", { value: h }))),
    el("div.reading-row.sermon-row", {}, field("Preacher", who), field("Title", honorific), field("Name", name), field("Position", job)),
    el("p.muted.small", {}, "Title is the person's style (The Rev., The Very Rev., The Rt. Rev. …): choose one or type your own. The parish's preachers are set once in ⚙ Settings → Parish details → Staff & preachers."),
  );
}

// ----- reading text -----

/** The text of a reading from the NRSV or NRSVue, pasted from a licensed
 *  source (the app cannot include it), laid out as slides. */
function readingPanel(c) {
  const citation = ed.doc.meta.citation ?? "";
  const textBlocks = ed.doc.blocks.filter((b) => b.kind === "paragraph" && !b.role).length;
  const current = extraOf(ed.doc, "bible");
  const version = el(
    "select",
    { disabled: app.readonly },
    [["NRSVue", "NRSVue (Updated Edition, 2021)"], ["NRSV", "NRSV (1989)"]].map(([v, l]) =>
      el("option", { value: v, selected: v === (current ?? app.service?.bible ?? "NRSVue") }, l),
    ),
  );
  const words = el(
    "select",
    { disabled: app.readonly },
    [[30, "Short slides (~30 words)"], [40, "~40 words a slide"], [55, "~55 words a slide"], [70, "Long slides (~70 words)"]].map(([v, l]) =>
      el("option", { value: v, selected: v === 40 }, l),
    ),
  );
  const paste = el("textarea", {
    placeholder: citation
      ? `Paste ${citation} here, copied from the page that opens with “Open ${citation}”. Headings, footnotes and the copyright notice are removed; verse numbers are kept for the slides (shown only if you choose).`
      : "Set the citation above first.",
    disabled: app.readonly,
  });
  const apply = async (text) => {
    await flush(true);
    const n = await call("reading_set_text", { id: c.id, text, version: version.value, words: Number(words.value) });
    if (n != null) toast(text ? `Reading text set: ${n} slide${n === 1 ? "" : "s"}` : "Reading text removed");
  };
  return el(
    "details.section.reading-panel",
    { open: !textBlocks },
    el("summary", {}, "Reading text", el("span.muted.small", {}, textBlocks ? ` · ${textBlocks} slides (${current ?? "?"})` : " · citation and responses only")),
    el(
      "div.reading-row",
      {},
      field("Bible", version),
      el("button", {
        disabled: !citation,
        title: "Opens the passage in your browser: Bible Gateway (NRSVue) or the Oremus Bible Browser (NRSV)",
        onclick: () => call("open_passage", { citation, version: version.value }),
      }, citation ? `Open ${citation} ↗` : "Open passage ↗"),
      field("Slides", words),
    ),
    paste,
    el(
      "div.reading-row",
      {},
      el("button.primary", { disabled: app.readonly, onclick: () => paste.value.trim() ? apply(paste.value) : toast("Paste the reading first.", "warn") }, "Apply"),
      textBlocks ? el("button", { disabled: app.readonly, onclick: () => apply("") }, "Remove text") : null,
    ),
    el(
      "p.muted.small",
      {},
      "The NRSV and NRSVue are copyright the National Council of Churches, so the app cannot include their text. Copy the passage from a licensed source and paste it here. To credit the translation, add a line to the licence notice in ⚙ Settings → Parish details.",
    ),
  );
}

/** A reading's choice of showing its text on the slides (it sits under
 *  the item's name in the service list), and the paper it is shown on. */
function slideTextToggle() {
  const shown = extraOf(ed.doc, "slide_text") === "true";
  const paper = el(
    "label.field.inline",
    { hidden: !shown, title: "The paper behind the scripture, on the sanctuary screen and across the lower third of the live stream (unless the item has a look of its own under Appearance)." },
    el("span", {}, "Paper"),
    el(
      "select",
      {
        disabled: app.readonly,
        onchange: (e) => {
          setExtra("slide_paper", e.target.value);
          changed();
        },
      },
      [["", "Old paper"], ["heavy", "Heavy paper"]].map(([v, l]) => el("option", { value: v, selected: v === (extraOf(ed.doc, "slide_paper") ?? "") }, l)),
    ),
  );
  // The numbers come with the text; readings added by an older version (or
  // typed) have none.
  const numbered = ed.doc.blocks.some((b) => b.kind === "paragraph" && !b.role && b.lines.flat().some((s) => /[⁰¹²³⁴-⁹]/.test(s.text)));
  const hasText = ed.doc.blocks.some((b) => b.kind === "paragraph" && !b.role);
  const numbersOn = extraOf(ed.doc, "slide_verse_numbers") === "true";
  const missing = el(
    "span.small.warn-text",
    { hidden: !shown || !numbersOn || numbered || !hasText },
    "This text has no verse numbers. Add it again to get them: Refill in the bulletin's Reading texts…, or paste it under Reading text.",
  );
  const numbers = el(
    "label.toggle",
    { hidden: !shown, title: "Each verse's number, raised, before its first word, on the sanctuary screen and the live stream. The bulletin and script print the text without them." },
    el("input", {
      type: "checkbox",
      checked: numbersOn,
      disabled: app.readonly,
      onchange: (e) => {
        setExtra("slide_verse_numbers", e.target.checked ? "true" : "");
        missing.hidden = !e.target.checked || numbered || !hasText;
        changed();
      },
    }),
    "Verse numbers",
  );
  return el(
    "div.slide-text-row",
    {},
    el(
      "label.toggle",
      { title: "Off: the slides show the reading's title and the responses; the congregation follows in the bulletin. The bulletin and script print the text either way." },
      el("input", {
        type: "checkbox",
        checked: shown,
        disabled: app.readonly,
        onchange: (e) => {
          setExtra("slide_text", e.target.checked ? "true" : "");
          paper.hidden = numbers.hidden = !e.target.checked;
          missing.hidden = !e.target.checked || extraOf(ed.doc, "slide_verse_numbers") !== "true" || numbered || !hasText;
          changed();
        },
      }),
      "Show the reading on the slides (otherwise just the title and responses)",
    ),
    paper,
    numbers,
    missing,
  );
}

/** Inserts a copy of the psalm's first antiphon (music + words) at `index`. */
function insertAntiphon(index) {
  const blocks = ed.doc.blocks;
  const start = blocks.findIndex(isAntiphonHeading);
  let group;
  if (start >= 0) {
    let end = start + 1;
    while (end < blocks.length && blocks[end].kind !== "heading" && blocks[end].kind !== "slide_break" && blocks[end].kind !== "output_break") end++;
    group = clone(blocks.slice(start, end));
  } else {
    group = [
      { kind: "heading", level: 1, text: "Antiphon" },
      { kind: "image", alt: "Antiphon", src: "" },
      { kind: "paragraph", role: "Antiphon", lines: [] },
    ];
  }
  // The antiphon is its own slide: drop a slide break here, and start the
  // psalm's section again if verses follow.
  if (blocks[index]?.kind === "slide_break") blocks.splice(index, 1);
  if (blocks[index - 1]?.kind === "slide_break") {
    blocks.splice(index - 1, 1);
    index -= 1;
  }
  const next = blocks[index];
  if (next && next.kind !== "heading") group.push({ kind: "heading", level: 1, text: ed.doc.meta.citation || ed.doc.meta.title });
  blocks.splice(index, 0, ...group);
  changed();
  renderBlocks(undefined, index);
}

// ----- blocks -----

function blockList() {
  const list = el("div#blocks.blocks");
  list.addEventListener("focusin", (e) => {
    const row = e.target.closest(".brow");
    if (row) ed.at = Number(row.dataset.index);
  });
  renderBlocks(list);
  return list;
}

function renderBlocks(list = document.getElementById("blocks"), focusIndex = null) {
  const blocks = ed.doc.blocks;
  // A block about to be focused is never folded away.
  if (focusIndex != null) {
    const h = headingBefore(focusIndex);
    if (h != null && h < focusIndex) folded().delete(sectionKey(h));
  }
  const children = [divider(0)];
  let paraCount = 0;
  let hiding = false;
  blocks.forEach((b, i) => {
    if (b.kind === "heading") hiding = isFolded(i);
    const row = blockRow(b, i, b.kind === "paragraph" ? paraCount++ : 0);
    const after = divider(i + 1);
    // A folded section shows its heading only; the gap before the next
    // section stays, to add something there.
    if (hiding && b.kind !== "heading") row.hidden = true;
    if (hiding && blocks[i + 1] && blocks[i + 1].kind !== "heading") after.hidden = true;
    children.push(row, after);
  });
  if (!blocks.length) children.push(el("p.placeholder", {}, "No blocks yet. Use ( + ADD BLOCK ) to start."));
  list.replaceChildren(...children);
  // Folding redraws the rows: a Prayer Book text stays shown, not edited.
  if (root?.classList.contains("ed-locked")) lockText();
  refreshWordsBar();
  if (focusIndex != null) focusBlock(focusIndex);
}

// ----- sections: a heading and the blocks under it, folded away or shown -----

const folded = () => {
  if (!ed.collapsed.has(ed.id)) ed.collapsed.set(ed.id, new Set());
  return ed.collapsed.get(ed.id);
};
/** A heading, by its words and which of the headings with those words it is,
 *  so a section stays folded when the item is reloaded. */
function sectionKey(i) {
  const text = ed.doc.blocks[i].text ?? "";
  const nth = ed.doc.blocks.slice(0, i).filter((b) => b.kind === "heading" && (b.text ?? "") === text).length;
  return `${nth}|${text}`;
}
const isFolded = (i) => folded().has(sectionKey(i));
function headingBefore(i) {
  for (let j = Math.min(i, ed.doc.blocks.length - 1); j >= 0; j--) if (ed.doc.blocks[j].kind === "heading") return j;
  return null;
}
/** How many blocks a heading's section holds (up to the next heading). */
function sectionSize(i) {
  let n = 0;
  for (let j = i + 1; j < ed.doc.blocks.length && ed.doc.blocks[j].kind !== "heading"; j++) n++;
  return n;
}
function foldSection(i, fold) {
  const key = sectionKey(i);
  if (fold) folded().add(key);
  else folded().delete(key);
  renderBlocks();
}
function foldAll(fold) {
  const set = folded();
  set.clear();
  if (fold) ed.doc.blocks.forEach((b, i) => b.kind === "heading" && sectionSize(i) && set.add(sectionKey(i)));
  renderBlocks();
}

// ----- the words' toolbar: add at the block last worked in, fold sections -----

/** Where the toolbar adds: after the block last worked in, else at the end. */
const addAt = () => (ed.at != null && ed.at < ed.doc.blocks.length ? ed.at + 1 : ed.doc.blocks.length);

function wordsBar() {
  if (app.readonly) return el("div#words-bar.words-bar", {}, el("strong", {}, "Words"), el("span.spacer"), el("span#fold-all.fold-all"));
  return el(
    "div#words-bar.words-bar",
    {},
    el("strong", {}, "Words"),
    el(
      "span.words-add",
      {},
      el("button.small", { title: "A new block after the one you were in (⌘↵ in a block)", onclick: () => insertBlock(addAt(), { kind: "paragraph", role: suggestRole(addAt()), lines: [] }) }, "+ Block"),
      el("button.small", { title: "A section heading (starts a slide) after the block you were in", onclick: () => insertBlock(addAt(), { kind: "heading", level: 2, text: "" }) }, "§ Heading"),
      el("button.small", { title: "Start a new slide after the block you were in", onclick: () => insertBlock(addAt(), { kind: "slide_break" }) }, "⎯ New slide"),
      el("button.small", { title: "A sheet-music snippet after the block you were in", onclick: () => insertBlock(addAt(), { kind: "image", alt: "", src: "" }) }, "♪ Music"),
      isPrayersItem() ? nameMenu() : null,
    ),
    el("span.spacer"),
    el("span#fold-all.fold-all"),
  );
}

// ----- markers for the prayer list's names (Library: Prayers of the People) -----

/** The markers, and what each reads (names.rs, MARKERS). */
const NAME_MARKERS = [
  ["Bishops", "the Archbishop, the Presiding Bishop and our Bishop(s)"],
  ["Clergy", "the clergy"],
  ["Leaders", "those in authority"],
  ["City", "the town or city"],
  ["Sick", "the sick and those in need"],
  ["Departed", "the departed"],
  ["Thanksgivings", "thanksgivings"],
  ["Saints", "saints remembered"],
];

/** A Prayers of the People being edited in the Library (markers in a
 *  service's own prayers would do nothing: they are made from the Library's). */
function isPrayersItem() {
  if (app.mode !== "planner" || ed.id !== "library-item") return false;
  const extra = (k) => ed.doc?.meta.extra?.find(([x]) => x === k)?.[1] ?? "";
  return /^(rite1\/)?prayers-of-the-people/.test(extra("based_on")) || extra("uses") === "prayers_of_the_people";
}

/** Where the caret last was in the words (a menu takes the focus). */
let lastCaret = null;
document.addEventListener("selectionchange", () => {
  const sel = getSelection();
  if (sel.rangeCount && sel.anchorNode?.parentElement?.closest?.("#blocks [contenteditable]")) lastCaret = sel.getRangeAt(0).cloneRange();
});

/** Insert name ▾: a marker at the caret ({Sick}). */
function nameMenu() {
  const menu = el(
    "select.small.name-menu",
    {
      title: "Where the prayer list's names are read. Put [ ] around words to be left out when there are no names: [, especially {Sick}]",
      onchange: () => {
        const name = menu.value;
        menu.value = "";
        const box = lastCaret?.startContainer.parentElement?.closest?.("[contenteditable]") ?? (lastCaret?.startContainer.closest?.("[contenteditable]"));
        if (!name || !box?.isConnected) return toast("Click in the prayer where the names go, then choose from Insert name.", "warn");
        box.focus();
        const sel = getSelection();
        sel.removeAllRanges();
        sel.addRange(lastCaret);
        document.execCommand("insertText", false, `{${name}}`);
      },
    },
    el("option", { value: "" }, "Insert name ▾"),
    NAME_MARKERS.map(([m, what]) => el("option", { value: m }, `{${m}} — ${what}`)),
  );
  return menu;
}

/** Fold all / Show all, when there are sections to fold. */
function refreshWordsBar() {
  const host = document.getElementById("fold-all");
  if (!host || !ed.doc) return;
  const heads = ed.doc.blocks.map((b, i) => (b.kind === "heading" && sectionSize(i) ? i : -1)).filter((i) => i >= 0);
  if (heads.length < 2) return host.replaceChildren();
  const anyOpen = heads.some((i) => !isFolded(i));
  host.replaceChildren(
    anyOpen
      ? el("button.small", { title: "Fold every section to its heading", onclick: () => foldAll(true) }, "▸ Fold all")
      : el("button.small", { title: "Show every section", onclick: () => foldAll(false) }, "▾ Show all"),
  );
}

function focusBlock(i, atEnd = false) {
  const row = document.querySelector(`#blocks .brow[data-index="${i}"]`);
  const target = row?.querySelector("[contenteditable], input");
  if (!target) return;
  target.focus();
  if (atEnd && target.isContentEditable) {
    const r = document.createRange();
    r.selectNodeContents(target);
    r.collapse(false);
    const sel = getSelection();
    sel.removeAllRanges();
    sel.addRange(r);
  }
}

/** Role for a newly added speaker block: alternate with the previous one. */
function suggestRole(index) {
  const before = ed.doc.blocks.slice(0, index).filter((b) => b.kind === "paragraph" && b.role);
  const last = before[before.length - 1];
  if (isHymn()) {
    // Answering parts answer each other; otherwise the next verse.
    const answer = { Cantor: "All", Call: "All", "This Side": "That Side", "That Side": "This Side", "Left Side": "Right Side", "Right Side": "Left Side", Men: "Women", Women: "Men" }[last?.role];
    if (answer) return answer;
    const n = Math.max(0, ...ed.doc.blocks.map((b) => (b.kind === "paragraph" && /^\d+$/.test(b.role ?? "") ? Number(b.role) : 0)));
    return String(n + 1);
  }
  if (!last) return "Celebrant";
  if (last.role === "All") return "All";
  if (last.role !== "People") return "People";
  const speaker = [...before].reverse().find((b) => b.role !== "People" && b.role !== "All" && b.role !== "Rubric");
  return speaker?.role ?? "Celebrant";
}

function insertBlock(index, block) {
  ed.doc.blocks.splice(index, 0, block);
  changed();
  renderBlocks(undefined, index);
}

function divider(index) {
  if (app.readonly) return el("div.divider.ro");
  return el(
    "div.divider",
    {},
    el(
      "button.add-block",
      { onclick: () => insertBlock(index, { kind: "paragraph", role: suggestRole(index), lines: [] }) },
      "( + ADD BLOCK )",
    ),
    el(
      "span.add-more",
      {},
      el("button", { onclick: () => insertBlock(index, { kind: "heading", level: 2, text: "" }), title: "Section heading (starts a slide)" }, "§ Heading"),
      el("button", { onclick: () => insertBlock(index, { kind: "slide_break" }), title: "Start a new slide here" }, "⎯ New slide"),
      el("button", { onclick: () => insertBlock(index, { kind: "image", alt: "", src: "" }), title: "Sheet-music snippet" }, "♪ Music"),
      isPsalm()
        ? el("button.antiphon-btn", { onclick: () => insertAntiphon(index), title: "Insert a copy of the first antiphon here" }, "♫ Antiphon")
        : null,
    ),
  );
}

function rowTools(i) {
  // (Appended directly: an empty string, not null, which would print "null".)
  if (app.readonly) return "";
  const n = ed.doc.blocks.length;
  const move = (to) => {
    const [b] = ed.doc.blocks.splice(i, 1);
    ed.doc.blocks.splice(to, 0, b);
    changed();
    renderBlocks(undefined, to);
  };
  return el(
    "div.brow-tools",
    {},
    el("button.icon", { title: "Move up", disabled: i === 0, onclick: () => move(i - 1) }, "↑"),
    el("button.icon", { title: "Move down", disabled: i === n - 1, onclick: () => move(i + 1) }, "↓"),
    el(
      "button.icon.danger",
      {
        title: "Delete block",
        onclick: () => {
          ed.doc.blocks.splice(i, 1);
          changed();
          renderBlocks(undefined, Math.max(0, i - 1));
        },
      },
      "✕",
    ),
  );
}

/** Where a rubric appears, by the usual rule: the bulletin and the script,
 *  not the slides (a psalm's rubrics: not the bulletin).
 *  crates/episco-core/src/shows.rs, `rubric_on`. */
const RUBRIC_PLACES = [
  ["sanctuary", "Sanctuary"],
  ["stream", "Live stream"],
  ["bulletin", "Bulletin"],
  ["script", "Script"],
];
const rubricUsual = () => [...(isPsalm() ? [] : ["bulletin"]), "script"];

/** Tick boxes under a rubric's role: where this rubric appears. Untouched,
 *  it follows the usual rule; ticking or unticking one gives it its own
 *  places (saved as `[Rubric: bulletin, script]`), and “Usual” goes back. */
function rubricPlaces(b) {
  const box = el("div.rubric-places");
  const draw = () => {
    const on = b.on ?? rubricUsual();
    box.replaceChildren(
      ...RUBRIC_PLACES.map(([key, label]) =>
        el(
          "label.rubric-place",
          { title: `Show this rubric ${key === "stream" ? "on the live stream" : key === "sanctuary" ? "on the sanctuary screen" : `in the ${label.toLowerCase()}`}` },
          el("input", {
            type: "checkbox",
            checked: on.includes(key),
            disabled: app.readonly,
            onchange: (e) => {
              const now = new Set(b.on ?? rubricUsual());
              if (e.target.checked) now.add(key);
              else now.delete(key);
              b.on = RUBRIC_PLACES.map(([k]) => k).filter((k) => now.has(k));
              draw();
              changed();
            },
          }),
          label,
        ),
      ),
      b.on
        ? el(
            "button.link.small",
            {
              disabled: app.readonly,
              title: "Show this rubric where rubrics usually show: the live stream, the bulletin and the script",
              onclick: () => {
                delete b.on;
                draw();
                changed();
              },
            },
            "Usual",
          )
        : el("span.muted.small", {}, "Usual places"),
    );
  };
  draw();
  return box;
}

function applyRoleStyle(row, role) {
  const info = role ? roleInfo(role) : null;
  row.dataset.role = role ?? "";
  const antiphon = /^antiphon$/i.test(role ?? "");
  row.style.setProperty("--bar", info?.style.editor_bar_color ?? (antiphon ? "#efe3c0" : "#f2f2f2"));
  row.style.setProperty("--accent", info?.style.editor_accent_color ?? (antiphon ? "#9a7a1c" : "#9a9a9a"));
  row.classList.toggle("people", role === "People" || role === "All");
  row.classList.toggle("rubric", role === "Rubric");
}

function blockRow(b, i, paraIndex) {
  const row = el(`div.brow.brow-${b.kind}`, { dataset: { index: i } });
  if (b.kind === "paragraph") {
    row.classList.add(paraIndex % 2 ? "odd" : "even");
    applyRoleStyle(row, b.role);
    // A hymn's parts are the song's own (verses, refrain …), not speakers.
    const roles = isHymn() ? hymnRoles() : app.vocab.roles.map((r) => [r.role, r.role]);
    if (isPsalm()) roles.unshift(["Antiphon", "Antiphon"]);
    row.classList.toggle("antiphon", /^antiphon$/i.test(b.role ?? ""));
    if (b.role && !roles.some(([r]) => r === b.role)) {
      // A number is a verse number (psalms, hymns), not a speaker.
      const standard = app.vocab.roles.some((r) => r.role === b.role);
      roles.push([b.role, /^\d/.test(b.role) ? `Verse ${b.role}` : standard ? b.role : `${b.role} (custom)`]);
    }
    const roleSel = select([["", "— Text —"], ...roles], b.role, (val) => {
      setField(b, "role", val);
      // Only the people's parts are bold: a part given to the priest (or
      // another leader) loses any bold it had.
      const unbold = isLeaderRole(b.role) && (b.lines ?? []).some((l) => l.some((x) => x.bold));
      // Only a rubric chooses where it appears.
      const places = b.role === "Rubric" ? rubricPlaces(b) : null;
      if (b.role !== "Rubric") delete b.on;
      row.querySelector(".rubric-places")?.replaceWith(...(places ? [places] : []));
      if (places && !row.querySelector(".rubric-places")) roleSel.after(places);
      if (unbold) b.lines = b.lines.map((l) => l.map(({ bold: _b, ...rest }) => rest));
      applyRoleStyle(row, b.role);
      row.classList.toggle("antiphon", /^antiphon$/i.test(b.role ?? ""));
      changed();
      if (unbold) renderBlocks(undefined, i);
    });
    roleSel.className = "role-select";

    // A verse is sung by the choir (plain) or the people (bold).
    let who = null;
    // (A psalm's verses; a hymn is sung by all.)
    if (isVerse(b) && isPsalm()) {
      // Said side to side: the first side's verses plain, the other's bold
      // (shown in each side's colour, not bold).
      const sides = psalmSides(ed.doc);
      const tint = () => {
        text.style.color = sides ? verseColor(sides, b) : "";
        row.classList.toggle("verse-people", !sides && isPeopleVerse(b));
      };
      const parts = sides
        ? sides.first === "right"
          ? [["choir", "Right Side"], ["people", "Left Side"]]
          : [["choir", "Left Side"], ["people", "Right Side"]]
        : [["choir", "Choir"], ["people", "People"]];
      who = select(parts, isPeopleVerse(b) ? "people" : "choir", (val) => {
        const bold = val === "people";
        b.lines = b.lines.map((l) => l.map((x) => (bold ? { ...x, bold: true } : (({ bold: _b, ...rest }) => rest)(x))));
        linesToDom(text, b.lines);
        tint();
        changed();
      });
      who.className = "who-select";
      who.title = sides ? "Which side says this verse: each side's verses are in its colour" : "Who sings this verse: the people's verses are bold";
      queueMicrotask(tint);
    }

    const text = el("div.btext", {
      contentEditable: app.readonly ? "false" : "true",
      spellcheck: true,
      oninput: () => {
        b.lines = domToLines(text);
        changed();
      },
      onpaste: (e) => {
        e.preventDefault();
        // (Empty lines in pasted text are not kept; one typed here is.)
        document.execCommand("insertText", false, e.clipboardData.getData("text/plain").replace(/\r?\n([ \t]*\r?\n)+/g, "\n"));
      },
      onkeydown: (e) => blockKeys(e, b, i, text),
    });
    linesToDom(text, b.lines);
    row.append(el("div.brow-side", {}, roleSel, who, b.role === "Rubric" ? rubricPlaces(b) : null), text, rowTools(i));
  } else if (b.kind === "heading") {
    row.classList.toggle("antiphon-head", isAntiphonHeading(b));
    const size = sectionSize(i);
    const isShut = size > 0 && isFolded(i);
    row.classList.toggle("folded", isShut);
    row.append(
      el(
        "div.brow-side",
        {},
        size
          ? el("button.sec-toggle", { title: isShut ? "Show this section" : "Fold this section to its heading", "aria-expanded": String(!isShut), onclick: () => foldSection(i, !isShut) }, isShut ? "▸" : "▾")
          : null,
        el("span.kind-label", {}, isAntiphonHeading(b) ? "♫ Antiphon" : "Section"),
        isShut ? el("div.sec-sum", {}, size === 1 ? "1 block folded" : `${size} blocks folded`) : null,
      ),
      el("input.heading-input", {
        value: b.text,
        placeholder: "Heading (starts a new slide)",
        disabled: app.readonly,
        oninput: (e) => {
          b.text = e.target.value;
          changed();
        },
      }),
      rowTools(i),
    );
  } else if (b.kind === "image") {
    const preview = el("img.score-thumb", { alt: "" });
    const refresh = () => {
      preview.hidden = !b.src;
      if (b.src) preview.src = assetUrl(cue(), b.src);
    };
    preview.onerror = () => (preview.hidden = true);
    refresh();
    const src = el("input", {
      value: b.src,
      placeholder: "scores/hymn-436-refrain.png",
      disabled: app.readonly,
      oninput: (e) => {
        b.src = e.target.value.trim();
        refresh();
        changed();
      },
    });
    row.append(
      el("div.brow-side", {}, el("span.kind-label", {}, "♪ Music")),
      el(
        "div.image-fields",
        {},
        el("div.image-inputs", {}, src, app.readonly ? null : el("button", {
          onclick: async () => {
            const path = await pickMedia({ kind: "image", relativeTo: cue()?.content.source ?? null });
            if (path) {
              b.src = src.value = path;
              refresh();
              changed();
            }
          },
        }, "Choose…")),
        el("input", {
          value: b.alt,
          placeholder: "Caption, e.g. Hymn 436, refrain",
          disabled: app.readonly,
          oninput: (e) => {
            b.alt = e.target.value;
            changed();
          },
        }),
        el(
          "label.toggle.words-toggle",
          { title: "The words are in the picture and also typed after it on its slide: the bulletin and script print the music, the sanctuary shows the words, the stream both (change it under “Where it shows”)." },
          el("input", {
            type: "checkbox",
            checked: Boolean(b.words),
            disabled: app.readonly,
            onchange: (e) => {
              if (e.target.checked) b.words = true;
              else delete b.words;
              changed();
              refreshShows();
            },
          }),
          "This music includes the words after it",
        ),
        preview,
      ),
      rowTools(i),
    );
  } else {
    // A slide break on both screens, or on one only (`--- stream`).
    const on = b.kind === "output_break" ? b.output : "";
    const which = select(
      [["", "Both screens"], ["sanctuary", "Sanctuary only"], ["stream", "Live stream only"]],
      on,
      (val) => {
        const next = val ? { kind: "output_break", output: val } : { kind: "slide_break" };
        for (const k of Object.keys(b)) delete b[k];
        Object.assign(b, next);
        changed();
        renderBlocks(undefined, i);
      },
    );
    which.className = "break-on";
    which.title = "The live stream runs the sanctuary's slides together where they fit; a break for the live stream only is always kept there.";
    row.append(
      el("div.brow-side", {}, el("span.kind-label", {}, "Slide")),
      el("div.break-line", {}, on ? `new slide on the ${on === "stream" ? "live stream" : "sanctuary"} only` : "new slide"),
      which,
      rowTools(i),
    );
  }
  return row;
}

function blockKeys(e, b, i, text) {
  const mod = e.metaKey || e.ctrlKey;
  if (mod && (e.key === "b" || e.key === "i")) {
    e.preventDefault();
    document.execCommand(e.key === "b" ? "bold" : "italic");
  } else if (mod && e.key === "Enter") {
    // New speaker block after this one.
    e.preventDefault();
    insertBlock(i + 1, { kind: "paragraph", role: suggestRole(i + 1), lines: [] });
  } else if (e.key === "Tab" && !mod && !e.altKey) {
    // Indent (Shift: outdent) the line the cursor is on, as the Prayer Book
    // sets the Creed and the Lord's Prayer.
    const sel = getSelection();
    let node = sel?.anchorNode;
    while (node && node.parentNode !== text) node = node.parentNode;
    if (!node || node.nodeName !== "DIV") return;
    e.preventDefault();
    const level = Math.max(0, Math.min(6, (Number(node.dataset.indent) || 0) + (e.shiftKey ? -1 : 1)));
    setIndent(node, level);
    b.lines = domToLines(text);
    changed();
  } else if (e.key === "Backspace" && !text.textContent.trim() && b.lines.length === 0) {
    // Backspace in an empty block removes it.
    e.preventDefault();
    ed.doc.blocks.splice(i, 1);
    changed();
    renderBlocks();
    focusBlock(Math.max(0, i - 1), true);
  }
}

// ----- announcements -----

function announcementsPanel(c) {
  const deck = app.service?.announcements_deck;
  return el(
    "div.ann-panel",
    {},
    field(
      "Mode",
      select(
        [
          ["single_pass", "One time through · Next shows each slide, then the next part of the service"],
          ["loop", "Repeating · a new slide every 9 seconds"],
        ],
        c.content.mode,
        (mode) => call("set_announcement_mode", { id: c.id, mode }),
      ),
    ),
    el(
      "p.muted",
      {},
      !deck
        ? "No announcements deck is set for this service. Add its Google Slides link in ⚙ Settings → Service settings → Slides and screens."
        : c.content.mode === "loop"
          ? "The deck loops on its own, a slide every 9 seconds, until you move on."
          : (c.content.slides ?? 1) > 1
            ? `Next / Prev step through the deck’s ${c.content.slides} slides, then on to the next item. Click any slide in the Slides tab to show it.`
            : "Waiting for the deck’s slides (it downloads from Google when the service opens).",
    ),
    deck ? el("p.muted.small", {}, `Deck: ${deck}`) : null,
    el(
      "div.reading-row",
      {},
      el("button.small", { onclick: () => document.getElementById("btn-settings").click() }, "⚙ Deck settings…"),
      deck
        ? el("button.small", {
            title: "Download the deck again after changing it in Google Slides",
            onclick: async () => {
              const f = await call("deck_fetch", { url: deck, refresh: true });
              if (f) toast("Slides downloaded");
            },
          }, "↻ Refresh slides")
        : null,
    ),
  );
}

// ----- saving -----

async function save(saveAs) {
  const c = cue();
  if (!c || c.content.kind !== "liturgy" || app.readonly) return;
  await flush(true); // saving writes what is live, so apply held edits first
  const path = await call("save_cue", { id: c.id, saveAs });
  if (path) toast(`Saved ${path}`);
}

// ---------- Source tab ----------

async function showSource() {
  if (!ed.doc) {
    sourceArea.value = "";
    sourceArea.disabled = true;
    sourceStatus.textContent = "Select a text item in the timeline.";
    return;
  }
  sourceArea.disabled = app.readonly;
  sourceArea.value = (await call("format_ewm", { document: ed.doc })) ?? "";
  sourceStatus.textContent = "";
}

async function applySource() {
  if (!ed.doc || app.readonly) return;
  const parsed = await call("parse_ewm", { source: sourceArea.value });
  if (!parsed) return;
  sourceStatus.textContent = parsed.warnings.length
    ? parsed.warnings.map((w) => `line ${w.line}: ${w.message}`).join(" · ")
    : `${parsed.document.blocks.length} blocks · OK`;
  reportWarnings(parsed.warnings.map((w) => `line ${w.line}: ${w.message}`));
  ed.doc = parsed.document;
  ed.dirty = true;
  render(cue());
  await flush(true);
}
