// Center pane, "Library" tab: reusable items (built-in Rite II texts and
// the operator's own saved items), browsable by type, with previews; plus the
// "Propers" dialog: the Collect, readings and psalm for a date from the lectionary.

import { editLibraryItem, editParishVersion, newLibraryItem } from "/js/control/libedit.js";
import { assetUrl, listen } from "/js/bridge.js";
import { domSpans } from "/js/control/bulletin.js";
import { hymnNumber, mountStage, renderOutput } from "/js/render.js";
import { renderMedia } from "/js/control/media.js";
import { ask } from "/js/control/made.js";
import { app, call, el, titleCase, toast, helpLink } from "/js/control/util.js";

const lib = { entries: [], category: "all", query: "", selected: null, version: null, mine: false, view: "items", rite: "all", unfolded: new Set() };

// ---------- versions of Prayer Book items ----------

/** "13 Nov 2026" from YYYY-MM-DD. */
export function dayLabel(iso) {
  const [y, m, d] = (iso ?? "").split("-").map(Number);
  if (!y) return iso ?? "";
  return `${d} ${["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][m - 1]} ${y}`;
}

const baseName = (e) => (e.builtin ? e.id.replace(/^builtin:/, "") : e.base);
const groupOf = (e) => e.group ?? baseName(e);
/** Prayer Book texts listed as versions of one another (both Lord's
 *  Prayers): the Library lists them once, under the first. */
const grouped = (e) => lib.entries.some((x) => x.builtin && x !== e && x.group && x.group === groupOf(e));
const capital = (s) => (s ? s[0].toUpperCase() + s.slice(1) : s);
/** A title without its description in brackets ("The Lord's Prayer"). */
const bareTitle = (t) => t.replace(/\s+\([^()]*\)\s*$/, "");

/** Copies by the day they were made ("…--2026-12-13" before "…-2"). */
const byMade = (a, b) => (a.created ?? "").localeCompare(b.created ?? "") || a.id.length - b.id.length || a.id.localeCompare(b.id);

/** A built-in item (with the Prayer Book texts grouped with it) and the
 *  parish's copies: the Prayer Book's first, then the copies by date. */
function versionsOf(e) {
  if (isOwn(e)) return ownVersionsOf(e);
  const group = groupOf(e);
  if (!group) return [e];
  const bcp = lib.entries.filter((x) => x.builtin && groupOf(x) === group);
  const copies = lib.entries.filter((x) => x.base && groupOf(x) === group).sort(byMade);
  return [...bcp, ...copies];
}

// ---------- versions of the parish's own items ----------

/** One of the parish's own items (not a copy of a Prayer Book item). */
const isOwn = (e) => Boolean(e) && !e.builtin && !e.base;
/** The original of an own item's versions (itself, if it has none, or
 *  its original is gone). */
const ownLead = (e) => (e.version_of && lib.entries.find((x) => x.id === e.version_of)) || e;
const isOwnLead = (e) => isOwn(e) && ownLead(e) === e;
/** An own item's original, then its copies by the day they were made. */
function ownVersionsOf(e) {
  const lead = ownLead(e);
  if (!lead.version_of) return [lead];
  return [lead, ...lib.entries.filter((x) => x !== lead && !x.builtin && !x.base && x.version_of === lead.id).sort(byMade)];
}

/** What tells a version from the others: "Traditional (BCP)", or "BCP";
 *  a copy's description ("St. James"), else the day it was made; the
 *  original of the parish's own item, else "Original". */
function versionLabel(v) {
  if (v.builtin) return grouped(v) && v.version ? `${capital(v.version)} (BCP)` : "BCP";
  if (isOwnLead(v)) return v.version ?? "Original";
  return v.version ?? `Copy of ${dayLabel(v.created)}`;
}

/** The version double-clicking or adding a listed item uses: the default. */
const defaultOf = (e) => (e.builtin || isOwnLead(e) ? versionsOf(e).find((v) => v.default) ?? e : e);

/** Items | Media switch at the top of the Library. */
function viewSwitch() {
  return el(
    "div.seg.lib-views",
    {},
    [["items", "Items"], ["media", "Media"]].map(([v, l]) =>
      el(`button${lib.view === v ? ".active" : ""}`, { onclick: () => { lib.view = v; refresh(); } }, l),
    ),
  );
}

/** New items go after the selected cue, else at the end. */
function insertionPoint() {
  const i = app.selectedIndex();
  return i >= 0 ? i : null;
}

/**
 * With a hymn's place selected in the service (Entrance Hymn …), the list
 * shows hymns only, until something else is selected or another kind is
 * chosen.
 */
function followSelection() {
  const c = app.selectedCue?.();
  if (c?.category === "hymn") {
    if (lib.hymnsFor !== c.id) {
      lib.hymnsFor = c.id;
      lib.category = "hymn";
      lib.auto = true;
    }
  } else {
    lib.hymnsFor = null;
    if (lib.auto) lib.category = "all";
    lib.auto = false;
  }
}

const libraryShown = () => document.getElementById("tab-library")?.classList.contains("active");

// Done in the Library editor (libedit.js): show the item just saved.
document.addEventListener("episco:library-show", (e) => {
  // Shown whatever the search or filters were.
  Object.assign(lib, { selected: e.detail, query: "", category: "all", mine: false, rite: "all", view: "items" });
  refresh();
});

export function initLibrary() {
  app.on((what) => {
    if (what !== "selection" || lib.view !== "items" || !libraryShown()) return;
    const before = lib.category;
    followSelection();
    if (lib.category !== before) render();
  });
  listen("episco://storage", () => refresh());
  // Files from another computer (sync.rs): the lists only.
  listen("episco://library", () => refresh());
  document.querySelector('.tabs button[data-tab="library"]').addEventListener("click", () => {
    refresh();
    // Fetch the other computers' changes now (the list refreshes if any came).
    if (window.__TAURI__) window.__TAURI__.core.invoke("library_sync").catch(() => {});
  });
}

export async function refresh() {
  if (lib.view === "media") return renderMedia(document.getElementById("library"), viewSwitch());
  lib.entries = (await call("library_list")) ?? [];
  followSelection();
  render();
}

function matches(e) {
  if (lib.mine && e.builtin) return false;
  // A copy of a Prayer Book item is listed under it (and under ★ Mine);
  // so is a Prayer Book text grouped with another (the traditional Lord's
  // Prayer under the Lord's Prayer).
  if (e.base && !lib.mine) return false;
  if (e.builtin && e.group && e.group !== baseName(e)) return false;
  // So is a version of one of the parish's own items, under its original.
  if (isOwn(e) && !lib.mine && !isOwnLead(e)) return false;
  if (lib.rite !== "all" && e.rite && e.rite !== lib.rite) return false;
  if (lib.category !== "all" && e.category !== lib.category) return false;
  const q = lib.query.trim().toLowerCase();
  const text = (x) => `${x.title} ${x.version ?? ""} ${x.citation ?? ""} ${x.summary}`;
  return !q || (e.builtin || isOwnLead(e) ? versionsOf(e) : [e]).map(text).join(" ").toLowerCase().includes(q);
}

function render() {
  const root = document.getElementById("library");
  const cats = ["all", ...new Set(lib.entries.map((e) => e.category))];
  // A version of one of the parish's own items is shown under its original.
  const sel = lib.entries.find((e) => e.id === lib.selected);
  if (sel && isOwn(sel) && !isOwnLead(sel) && !lib.mine) Object.assign(lib, { selected: ownLead(sel).id, version: sel.id });
  const shown = lib.entries.filter(matches);
  if (!shown.some((e) => e.id === lib.selected)) lib.selected = shown[0]?.id ?? null;

  const search = el("input.lib-search", {
    type: "search",
    placeholder: "Search titles and text…",
    value: lib.query,
    oninput: (e) => {
      lib.query = e.target.value;
      const pos = e.target.selectionStart;
      render();
      const s = document.querySelector(".lib-search");
      s.focus();
      s.setSelectionRange(pos, pos);
    },
  });
  const chips = el(
    "div.chips",
    {},
    cats.map((c) =>
      el(`button.chip${lib.category === c ? ".active" : ""}`, { onclick: () => { lib.category = c; lib.auto = false; render(); } }, c === "all" ? "All" : titleCase(c)),
    ),
    el(`button.chip${lib.mine ? ".active" : ""}`, { title: "Only items you saved", onclick: () => { lib.mine = !lib.mine; render(); } }, "★ Mine"),
    ["I", "II"].map((r) =>
      el(`button.chip${lib.rite === r ? ".active" : ""}`, { title: `Only Rite ${r} texts (and those common to both)`, onclick: () => { lib.rite = lib.rite === r ? "all" : r; render(); } }, `Rite ${r}`),
    ),
  );
  const list = el(
    "div.lib-list",
    {},
    shown.length
      ? shown.map((e) =>
          el(
            `div.lib-row${e.id === lib.selected ? ".selected" : ""}`,
            {
              onclick: () => { lib.selected = e.id; lib.version = null; render(); },
              ondblclick: () => {
                const id = defaultOf(e).id;
                // A hymn on an empty hymn slot fills it (keeping "Entrance Hymn").
                const slot = e.category === "hymn" ? emptySlot() : null;
                return slot && !app.readonly ? fill(id, slot, e.title) : add([id]);
              },
            },
            el(
              "div.lib-title",
              {},
              e.builtin && grouped(e) ? bareTitle(e.title) : e.title,
              e.builtin
                ? el("span.badge", { title: "The Book of Common Prayer's text" }, "BCP")
                : e.base || (lib.mine && !isOwnLead(e))
                  ? el("span.badge.own", {}, `Copy · ${versionLabel(e)}`)
                  : el("span.badge.own", {}, "Mine"),
              e.builtin && !e.default ? el("span.badge.own", { title: "New services use the parish's default version" }, "Parish default") : null,
              isOwnLead(e) && e.version_of && !e.default ? el("span.badge.own", { title: "Adding this item uses its default version" }, `Default: ${versionLabel(defaultOf(e))}`) : null,
              hasVersions(e) ? foldToggle(e) : null,
              e.dupes?.length ? el("span.badge.dupe", { title: "This item is in the library more than once. Select it to keep one copy." }, `×${e.dupes.length + 1}`) : null,
            ),
            el("div.lib-meta", {}, [titleCase(e.category), e.rite ? `Rite ${e.rite}` : null, e.citation, e.season, `${e.slides} slide${e.slides === 1 ? "" : "s"}`].filter(Boolean).join(" · ")),
            el("div.lib-summary", {}, e.summary),
            hasVersions(e) && lib.unfolded.has(e.id) ? versionLines(e) : null,
          ),
        )
      : el("p.muted", {}, lib.query || lib.category !== "all" || lib.mine || lib.rite !== "all" ? "Nothing matches: try fewer words, or click All." : "The library is empty."),
  );
  const preview = el("div.lib-preview#lib-preview");
  root.replaceChildren(
    el(
      "div.lib-side",
      {},
      el(
        "div.lib-toolbar",
        {},
        viewSwitch(),
        search,
        el("button.small", { title: "The day's Collect, readings and psalm from the lectionary", onclick: openPropers }, "Propers…"),
        el("button.small.primary", { title: "A new hymn or text for the Library, made here without putting it in a service; or paste a text, or import hymns from files", disabled: app.readonly, onclick: () => newLibraryItem({ pasteText, importHymns }) }, "＋ New…"),
      ),
      chips,
      list,
      syncLine(),
      el("p.hint.muted", {}, "Double-click an item to add it after the selected cue (a hymn fills an empty hymn slot, such as the Entrance Hymn, keeping its name). Edit one of your items, or make a new one with ＋ New…, without putting it in a service."),
    ),
    preview,
  );
  if (lib.selected) showPreview(lib.selected);
}

async function showPreview(rowId) {
  const host = document.getElementById("lib-preview");
  const row = lib.entries.find((e) => e.id === rowId);
  // A Prayer Book item: show the chosen version, else the default.
  const versions = row ? versionsOf(row) : [];
  const chosen = versions.find((v) => v.id === lib.version) ?? (row ? defaultOf(row) : row);
  const id = chosen?.id ?? rowId;
  const entry = chosen;
  const cue = await call("library_preview", { id });
  if (!cue || lib.selected !== rowId) return;
  const slides = cue.content.slides.length ? cue.content.slides : [null];
  const grid = el("div.lib-slides");
  // EpiscoBulletin shows an item as the bulletin and the script print it
  // (the bulletin first); the slides are a click away.
  const planner = app.mode === "planner";
  const as = planner ? lib.previewAs ?? "bulletin" : "slides";
  const switcher = planner
    ? el(
        "div.seg.lib-preview-as",
        {},
        [["bulletin", "Bulletin"], ["script", "Script"], ["slides", "Slides"]].map(([k, l]) =>
          el(`button${k === as ? ".active" : ""}`, { onclick: () => { lib.previewAs = k; showPreview(rowId); } }, l),
        ),
      )
    : "";
  const printed = as === "slides" ? null : el("div.doc-page.lib-doc");
  host.replaceChildren(
    el(
      "div.lib-preview-head",
      {},
      el("div", {}, el("strong", {}, cue.title), el("div.muted.small", {}, [titleCase(cue.category), entry?.citation].filter(Boolean).join(" · "))),
      el(
        "div.lib-actions",
        {},
        entry && !entry.builtin ? el("button.small.danger-btn", { onclick: () => remove(entry) }, "Delete") : null,
        // Changed here, on its own: no service needed (libedit.js).
        entry && !entry.builtin ? el("button", { disabled: app.readonly, title: "Open it in the Editor to change its words, verses, hymn details or picture", onclick: () => editLibraryItem(entry.id) }, "Edit") : null,
        entry?.builtin ? el("button", { disabled: app.readonly, title: "The Prayer Book's own text can't be changed: this makes the parish's own version of it and opens that in the Editor", onclick: () => editParishVersion(entry.id) }, "Edit a parish version") : null,
        slotFor(cue) ? el("button", { disabled: app.readonly, title: `Put this hymn in the service as the ${slotFor(cue).title}`, onclick: () => fill(id, slotFor(cue)) }, `Use for ${slotFor(cue).title}`) : null,
        el(`button${slotFor(cue) ? "" : ".primary"}`, { disabled: app.readonly || !app.service, onclick: () => add([id]) }, "Add to service"),
      ),
    ),
    // (replaceChildren would print a null as "null".)
    entry?.dupes?.length ? dupeBar(entry) : "",
    entry && !entry.builtin ? usesBar(entry) : "",
    baseName(entry ?? {}) || isOwn(entry) ? versionBar(versions, entry) : "",
    switcher,
    printed ?? el("div.picker-sub", {}, "Sanctuary · Live Stream"),
    printed ?? grid,
  );
  if (printed) return showPrinted(printed, id, entry, as, rowId);
  // Render after attaching so text can be fitted.
  const snap = { service: app.service, state: { revision: 0 } };
  slides.forEach((slide, si) => {
    for (const output of ["sanctuary", "stream"]) {
      const thumb = el("div.thumb");
      grid.append(thumb);
      renderOutput(mountStage(thumb), snap, { cue, slide, pos: { cue: -1, slide: si } }, output);
    }
  });
}

/** The item as the bulletin (in full) or the script prints it. The
 *  parish's own items can be edited here, line by line. */
async function showPrinted(host, id, entry, kind, rowId) {
  const html = await call("library_print", { id, kind });
  if (html == null || lib.selected !== rowId) return;
  host.innerHTML = html;
  for (const img of host.querySelectorAll("img[data-path]")) img.src = assetUrl(null, img.dataset.path);
  const editable = entry && !entry.builtin && !app.readonly;
  host.title = editable ? "Click a line to change it; the item in the Library changes." : entry?.builtin ? "The Prayer Book's text: make a copy to change it." : "";
  if (!editable) return;
  for (const n of host.querySelectorAll(".ed")) {
    n.contentEditable = "true";
    n.spellcheck = true;
    n.dataset.orig = n.innerHTML;
    n.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        n.blur();
      } else if (e.key === "Escape") {
        n.innerHTML = n.dataset.orig;
        n.blur();
      }
    });
    n.addEventListener("blur", async () => {
      if (n.innerHTML === n.dataset.orig) return;
      const [block, line] = (n.dataset.src ?? "").split(":");
      const ok = await call("library_edit_line", {
        id,
        block: Number(block),
        line: line === undefined ? null : Number(line),
        edit: { action: "set", spans: domSpans(n) },
      });
      if (ok !== undefined) {
        n.dataset.orig = n.innerHTML;
        toast("Saved in the Library");
      }
    });
  }
}

/** The versions of a Prayer Book item: pick one to preview; make a copy,
 *  edit it, or make it the one services use. The parish's own items have
 *  versions the same way: their default is the one the Library adds. */
function versionBar(versions, shown) {
  const own = isOwn(shown);
  const name = own ? ownLead(shown).id : baseName(shown);
  const pick = (v) => {
    lib.version = v.id;
    // (An unfolded card marks the version shown.)
    if (lib.unfolded.has(lib.selected)) render();
    else showPreview(lib.selected);
  };
  const describe = (title, okLabel, value = "") =>
    ask(title, [["What makes this version different", "e.g. St. James, Sung, Said, Lent", value]], okLabel, "Shown in the Library and the Editor to tell the versions apart. Services show only the item's title.");
  const copy = async () => {
    const r = await describe("Make a copy", "Make a copy");
    if (!r) return;
    const id = await call("library_copy", { id: shown.id, version: r[0] || null });
    if (!id) return;
    toast(own ? "Copy made: change it with Edit" : "Copy made: edit it with “Add & edit”, then Save to Library");
    lib.version = id;
    await refresh();
  };
  const rename = async () => {
    const r = await describe("Describe this version", "Save", shown.version ?? "");
    if (!r) return;
    if ((await call("library_set_version", { id: shown.id, version: r[0] || null })) === undefined) return;
    lib.version = shown.id;
    await refresh();
  };
  const setDefault = async () => {
    const ok = await call("library_set_default", { base: name, id: shown.builtin ? null : shown.id });
    if (ok === undefined) return;
    if (own) toast(`Adding “${ownLead(shown).title}” from the Library uses “${versionLabel(shown)}”`);
    else toast(`New services use ${shown.builtin && !grouped(shown) ? "the Prayer Book's text" : `“${versionLabel(shown)}”`}`);
    lib.version = shown.id;
    await refresh();
  };
  const edit = async () => {
    if (!app.service) return toast("Open a service first (☰ Services).", "warn");
    const added = await call("library_add", { ids: [shown.id], after: insertionPoint() });
    if (!added?.length) return;
    app.select(added[0]);
    document.querySelector('.tabs button[data-tab="editor"]')?.click();
    toast("Added to the service. Edit it, then Save to Library to keep the changes in this copy.");
  };
  return el(
    "div.lib-versions",
    {},
    el("span.muted.small", {}, "Versions"),
    own && versions.length < 2
      ? el("span.muted.small", {}, "Only this one. Make a copy to keep another version (Sung, Said, for a season …).")
      : el(
          "div.seg",
          {},
          versions.map((v) =>
            el(
              `button${v.id === shown.id ? ".active" : ""}`,
              {
                title: v.builtin ? "The Book of Common Prayer's text" : isOwnLead(v) ? "The original" : `The parish's copy, made ${dayLabel(v.created)}`,
                onclick: () => pick(v),
              },
              versionLabel(v),
              v.default ? " ★" : "",
            ),
          ),
        ),
    el(
      "div.lib-version-actions",
      {},
      el("button.small", { disabled: app.readonly, title: own ? "Another version of this item, to change without changing this one" : "A copy of this version for the parish to edit", onclick: copy }, "Make a copy"),
      // (One of the parish's own items has Edit above.)
      shown.builtin || own ? null : el("button.small", { disabled: app.readonly, title: "Add this copy to the service and open it in the Editor", onclick: edit }, "Add & edit"),
      shown.builtin || (own && versions.length < 2) ? null : el("button.small", { disabled: app.readonly, title: "Change what tells this version from the others", onclick: rename }, "Describe…"),
      own && versions.length < 2
        ? null
        : shown.default
          ? el("span.muted.small", {}, own ? "★ Adding this item uses this version" : "★ New services use this version")
          : el("button.small", { disabled: app.readonly, title: own ? "Adding this item from the Library uses this version" : "New services, and adding this item, use this version", onclick: setDefault }, "Set as default"),
    ),
  );
}

/** A card listed with its other versions (a Prayer Book item with copies
 *  or grouped texts, or one of the parish's own items with copies). */
const hasVersions = (e) => (e.builtin || isOwnLead(e)) && versionsOf(e).length > 1;

/** "▸ 3 versions": unfolds the card to list them. */
function foldToggle(e) {
  const open = lib.unfolded.has(e.id);
  const n = versionsOf(e).length;
  return el(
    "button.lib-fold",
    {
      title: open ? "Hide the versions" : "Show the versions and what makes each different",
      "aria-expanded": String(open),
      onclick: (ev) => {
        ev.stopPropagation();
        if (open) lib.unfolded.delete(e.id);
        else lib.unfolded.add(e.id);
        render();
      },
      ondblclick: (ev) => ev.stopPropagation(),
    },
    `${open ? "▾" : "▸"} ${n} versions`,
  );
}

/** The versions under an unfolded card: each by its description, the
 *  default starred, the one previewed marked. Click to preview one;
 *  double-click to add that one. */
function versionLines(e) {
  const previewed = lib.selected === e.id ? lib.version ?? defaultOf(e).id : null;
  return el(
    "ul.lib-version-lines",
    {},
    versionsOf(e).map((v) =>
      el(
        `li${v.id === previewed ? ".current" : ""}`,
        {
          title: v.default ? "The default version" : "Click to see this version; double-click to add it",
          onclick: (ev) => {
            ev.stopPropagation();
            lib.selected = e.id;
            lib.version = v.id;
            render();
          },
          ondblclick: (ev) => {
            ev.stopPropagation();
            const slot = e.category === "hymn" ? emptySlot() : null;
            return slot && !app.readonly ? fill(v.id, slot, e.title) : add([v.id]);
          },
        },
        el("span.lib-version-name", {}, versionLabel(v), v.default ? " ★" : ""),
        el("span.muted", {}, v.builtin ? "The Prayer Book's text" : isOwnLead(v) ? "The original" : `Made ${dayLabel(v.created)}`),
      ),
    ),
  );
}

/** The selected hymn slot ("Entrance Hymn") a library hymn can go into. */
function slotFor(item) {
  if (item?.category !== "hymn" || !app.service) return null;
  const c = app.service.cues[app.selectedIndex()];
  // A hymn slot, or the Sanctus (said or sung): a hymnal setting can fill it.
  return c?.category === "hymn" || /sanctus/i.test(c?.title ?? "") ? c : null;
}

/** The selected item if it is a hymn slot still waiting for its hymn. */
function emptySlot() {
  const c = app.service?.cues[app.selectedIndex()];
  if (c?.category !== "hymn" || c.content.kind !== "liturgy") return null;
  const doc = c.content.document;
  const text = (doc?.blocks ?? []).map((b) => (b.lines ?? []).flat().map((x) => x.text).join("")).join(" ");
  return !doc?.meta?.hymn_number && /^Choose this hymn/.test(text.trim()) ? c : null;
}

/** Puts a library hymn into a slot; the slot keeps its name. */
async function fill(id, slot, title) {
  const ok = await call("library_fill_cue", { id, cue: slot.id });
  if (ok === undefined) return;
  app.select(slot.id);
  toast(`The ${slot.title} is now “${title ?? lib.entries.find((e) => e.id === lib.selected)?.title ?? "this hymn"}”`);
}

async function add(ids) {
  if (!app.service) return toast("Open a service first (☰ Services).", "warn");
  const added = await call("library_add", { ids, after: insertionPoint() });
  if (added?.length) {
    app.select(added[0]);
    toast(`Added to the service: ${lib.entries.find((e) => e.id === ids[0])?.title ?? ""}`);
  }
}

async function importHymns() {
  const r = await call("library_import_hymns");
  if (!r) return;
  if (r.added) toast(`Added ${r.added} hymn${r.added === 1 ? "" : "s"} to your library`);
  if (r.skipped.length) toast(`Skipped: ${r.skipped.join(", ")}`, "warn");
  lib.category = "hymn";
  await refresh();
}

/**
 * A prayer or rite pasted from the parish's own copy of a book that cannot
 * be built in (e.g. Enriching Our Worship), saved to the parish library.
 */
export function pasteText() {
  const title = el("input", { placeholder: "e.g. Eucharistic Prayer 1 (EOW)" });
  const type = el(
    "select",
    {},
    [["eucharistic_prayer", "Eucharistic Prayer"], ["prayers_of_the_people", "Prayers of the People"], ["prayer", "Prayer or dialogue"], ["collect", "Collect"], ["acclamation", "Acclamation"], ["anthem", "Anthem or canticle"], ["other", "Other"]].map(([v, l]) =>
      el("option", { value: v }, l),
    ),
  );
  const rite = el(
    "select",
    { title: "Eucharistic Prayers and Prayers of the People are offered for services in this rite" },
    [["", "Either"], ["II", "Rite II"], ["I", "Rite I"]].map(([v, l]) => el("option", { value: v }, l)),
  );
  const citation = el("input", { placeholder: "e.g. EOW 1, p. 57" });
  const text = el("textarea.paste-text", {
    rows: 14,
    placeholder:
      "Paste the text here.\n\nStart each speaker's part with their name, e.g.\nPresider\tThe Lord be with you.\nPeople\tAnd also with you.\n\nLines after it continue that part; a blank line starts a new paragraph. “Presider and People” or “All” is said together (bold). Instructions in [brackets] become rubrics.",
  });
  const field = (label, input) => el("label.field", {}, el("span", {}, label), input);
  const save = async (replace = false) => {
    let id;
    try {
      id = await window.__TAURI__.core.invoke("library_create_from_text", {
        title: title.value,
        category: type.value === "prayers_of_the_people" ? "prayer" : type.value,
        citation: citation.value || null,
        text: text.value,
        replace,
        uses: type.value === "prayers_of_the_people" ? "prayers_of_the_people" : null,
        rite: rite.value || null,
      });
    } catch (e) {
      const msg = String(e);
      if (msg.startsWith("exists:")) {
        const ok = await call("confirm", { title: "Replace library item", message: `Your library already has “${msg.slice(7)}”. Replace it?`, okLabel: "Replace" });
        if (ok) return save(true);
        return;
      }
      return toast(msg, "error");
    }
    overlay.remove();
    toast(`“${title.value.trim()}” added to your library`);
    lib.selected = id;
    await refresh();
  };
  const overlay = el(
    "div.modal-overlay",
    { onmousedown: (e) => e.target === overlay && overlay.remove() },
    el(
      "div.modal.wide",
      {},
      el("h3", {}, "Paste a text", helpLink("Library-and-Media#pasting-a-text")),
      el(
        "p.muted.small",
        {},
        "For texts the app cannot include, such as the Eucharistic Prayers of Enriching Our Worship (© Church Pension Fund): copy them from your parish's copy and paste here. The item is saved in the parish library folder, where everyone can use it; check it in the Editor afterwards.",
      ),
      el("div.home-row", {}, field("Title", title), field("Type", type), field("Rite", rite)),
      el(
        "p.muted.small",
        {},
        "A Eucharistic Prayer or Prayers of the People is then offered when a service is made (Schedule services) and in Service settings. A Eucharistic Prayer takes the place of the dialogue and the Sanctus, and the Proper Preface goes where the prayer says “Here a Proper Preface…” (the app marks that place after the opening words if the text has none).",
      ),
      field("Where it comes from (printed on the bulletin)", citation),
      text,
      el("div.modal-actions", {}, el("button", { onclick: () => overlay.remove() }, "Cancel"), el("button.primary", { onclick: () => save(false) }, "Add to library")),
    ),
  );
  document.body.append(overlay);
  title.focus();
}

/** A parish's own Prayers of the People or Eucharistic Prayer: offered when
 *  a service is made (and in Service settings). */
function usesBar(entry) {
  const rite = entry.rite ? `Rite ${entry.rite} services` : "services in either rite";
  if (entry.category === "eucharistic_prayer") {
    return el("div.lib-uses.muted.small", {}, `Offered as a Eucharistic Prayer for ${rite} (Schedule services, Service settings).`);
  }
  if (entry.category !== "prayer" || entry.base) return "";
  const on = entry.uses === "prayers_of_the_people";
  const toggle = async () => {
    const ok = await call("library_set_uses", { id: entry.id, uses: on ? null : "prayers_of_the_people" });
    if (ok === undefined) return;
    toast(on ? `“${entry.title}” is no longer offered as Prayers of the People` : `“${entry.title}” is offered as Prayers of the People`);
    await refresh();
  };
  return el(
    "label.lib-uses.field.check",
    { title: "Offer this prayer with the Prayer Book's forms of the Prayers of the People when a service is made" },
    el("input", { type: "checkbox", checked: on, disabled: app.readonly, onchange: toggle }),
    el("span", {}, `Prayers of the People (offered for ${rite})`),
  );
}

/** The other copies of an item: keep the one shown, remove the rest. */
function dupeBar(entry) {
  const others = entry.dupes.map((id) => lib.entries.find((e) => e.id === id)).filter(Boolean);
  const merge = async () => {
    const ok = await call("confirm", {
      title: "Keep one copy",
      message: `Keep this “${entry.title}” and remove the other ${others.length === 1 ? "copy" : `${others.length} copies`} (${others.map((o) => `“${o.title}”`).join(", ")}) from the library? Services keep their own words.`,
      okLabel: "Keep this one",
    });
    if (!ok) return;
    const n = await call("library_merge", { keep: entry.id, remove: entry.dupes });
    if (n === undefined) return;
    toast(`Removed ${n} cop${n === 1 ? "y" : "ies"}; “${entry.title}” stays`);
    await refresh();
  };
  return el(
    "div.lib-dupes",
    {},
    el("span", {}, `In the library ${others.length + 1} times: `, others.flatMap((o, i) => [i ? ", " : "", el("button.link", { onclick: () => { lib.selected = o.id; render(); } }, o.title)])),
    el("button.small", { disabled: app.readonly, title: "Keep this copy and remove the others", onclick: merge }, "Keep this one"),
  );
}

/** When the library last came in step with the other computers. */
function syncLine() {
  const line = el("p.lib-sync.muted.small");
  if (!window.__TAURI__) return line;
  window.__TAURI__.core.invoke("library_sync_status").then((st) => {
    if (!st?.shared) return;
    const at = st.at ? new Date(st.at * 1000).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }) : null;
    line.textContent = st.error
      ? `⚠ Not in step with the shared folder: ${st.error}`
      : st.waiting
        ? `⇣ ${st.waiting} change${st.waiting === 1 ? "" : "s"} from the other computer still downloading (Google Drive)…`
        : at
          ? `✓ In step with the other computers · checked ${at}`
          : "Checking the shared folder…";
    line.classList.toggle("warn", Boolean(st.error));
  }).catch(() => {});
  return line;
}

async function remove(entry) {
  const copies = isOwnLead(entry) ? versionsOf(entry).length - 1 : 0;
  const also = copies ? ` Its ${copies === 1 ? "copy" : `${copies} copies`} stay${copies === 1 ? "s" : ""}, and the oldest becomes the original.` : "";
  const what = isOwn(entry) && entry.version_of && !isOwnLead(entry) ? `the version “${versionLabel(entry)}” of “${entry.title}”` : `“${entry.title}”`;
  const ok = await call("confirm", { title: "Delete from library", message: `Delete ${what} from your library?${also}`, okLabel: "Delete" });
  if (!ok) return;
  await call("library_delete", { id: entry.id });
  lib.version = null;
  await refresh();
}

/** "Save to Library" for the cue in the editor. */
export async function saveCueToLibrary(cue) {
  let id;
  const based = cue.content.document?.meta.extra?.find(([k]) => k === "based_on")?.[1];
  try {
    id = await window.__TAURI__.core.invoke("library_save_cue", { id: cue.id, replace: false });
  } catch (e) {
    const msg = String(e);
    if (msg.startsWith("version:")) {
      // It came from one of the parish's copies (of a Prayer Book item or
      // of one of its own): update it, or keep both.
      const [created, , described] = msg.slice(8).split("|");
      const which = described ? `“${described}”` : created ? `the copy of ${dayLabel(created)}` : "the original";
      const how = await choose("Save to Library", `This is the parish's version of “${cue.title}”: ${which}.`, [
        ["update", `Update ${which}`],
        ["new", "Save as a new copy"],
      ]);
      if (!how) return;
      id = await call("library_save_cue", { id: cue.id, replace: false, version: how });
      if (id && !based) toast(how === "update" ? `Updated ${which}` : "Saved as a new version. Describe it in the Library, and set it as the default there to add it from the Library.");
      else if (id) toast(how === "update" ? `Updated ${which}` : "Saved as a new copy. Describe it in the Library; to use it in new services, set it as the default there.");
      return;
    }
    if (!msg.startsWith("exists:")) return toast(msg, "error");
    const ok = await call("confirm", {
      title: "Replace library item",
      message: `Your library already has “${msg.slice(7)}”. Replace it with this version?`,
      okLabel: "Replace",
    });
    if (!ok) return;
    id = await call("library_save_cue", { id: cue.id, replace: true });
  }
  if (id && based) toast(`Saved a parish copy of “${cue.title}”, dated today. To use it in new services, set it as the default in the Library.`);
  else if (id) toast(`Saved “${libraryName(cue)}” to your library`);
}

/** What the library calls an item: a hymn by its own name or number, not
 *  its place in the service. */
function libraryName(cue) {
  const m = cue.content.document?.meta ?? {};
  if (cue.category !== "hymn") return cue.title;
  return m.title && m.title !== cue.title ? m.title : hymnNumber(m) || "Hymn";
}

/** A small dialog of choices; resolves to the chosen key, or null. */
function choose(title, message, options) {
  return new Promise((resolve) => {
    const done = (v) => {
      overlay.remove();
      resolve(v);
    };
    const overlay = el(
      "div.modal-overlay",
      { onmousedown: (e) => e.target === overlay && done(null) },
      el(
        "div.modal",
        {},
        el("h3", {}, title),
        el("p", {}, message),
        el(
          "div.modal-actions",
          {},
          el("button", { onclick: () => done(null) }, "Cancel"),
          options.map(([k, l], i) => el(i === 0 ? "button.primary" : "button", { onclick: () => done(k) }, l)),
        ),
      ),
    );
    document.body.append(overlay);
  });
}

// ---------- Propers ----------

const KIND_LABELS = {
  collect: "Collect of the Day",
  first_reading: "First Reading",
  psalm: "Psalm",
  second_reading: "Second Reading",
  gospel: "Gospel",
  reading: "Reading",
};

/** The next Sunday (or today, if Sunday) as YYYY-MM-DD. */
function nextSunday() {
  const d = new Date();
  d.setDate(d.getDate() + ((7 - d.getDay()) % 7));
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/**
 * The Propers dialog: the day's Collect, readings and psalm from the
 * lectionary (by date), the psalms, lessons and canticles of the Daily
 * Office, or from a pasted lectionary page.
 */
export function openPropers() {
  const remember = (k, v) => { try { localStorage.setItem(k, v); } catch {} };
  const recall = (k, d) => { try { return localStorage.getItem(k) ?? d; } catch { return d; } };
  const svc = app.service;
  // The service's own choices win over the last ones used here.
  const serviceRite = svc ? (svc.rite === "I" ? "Rite I" : "Rite II") : null;
  const serviceTrack = svc ? `Track ${svc.track ?? 1}` : null;

  const results = el("div.propers-results");
  let parsed = null;

  /** Shows importable items with Collect (rite) and Readings (track) pickers. */
  const showItems = (data, note) => {
    parsed = data;
    if (!parsed?.items?.length) {
      results.replaceChildren(el("p.muted", {}, note ?? "No collect or readings found."));
      return;
    }
    const variantsOf = (pred) => [...new Set(parsed.items.filter(pred).map((i) => i.variant).filter(Boolean))];
    const rites = variantsOf((i) => i.kind === "collect");
    const tracks = variantsOf((i) => i.kind !== "collect" && /^Track/.test(i.variant ?? ""));
    const pick = (list, own, key, def) => {
      const want = own ?? recall(key, def);
      return list.includes(want) ? want : list.find((x) => x === def) ?? list[0];
    };
    const choice = {
      rite: pick(rites, serviceRite, "propers.rite", "Rite II"),
      track: pick(tracks, serviceTrack, "propers.track", "Track 1"),
    };
    const boxes = [];
    const applyChoice = () =>
      boxes.forEach(({ item, box }) => {
        const want = item.kind === "collect" ? choice.rite : /^Track/.test(item.variant ?? "") ? choice.track : null;
        box.checked = !item.alternative && (!want || item.variant === want);
      });
    const picker = (label, options, key, store) =>
      options.length > 1
        ? el(
            "label.field.inline",
            {},
            el("span", {}, label),
            el(
              "select",
              {
                onchange: (e) => {
                  choice[key] = e.target.value;
                  remember(store, e.target.value);
                  applyChoice();
                },
              },
              options.map((o) => el("option", { value: o, selected: o === choice[key] }, o)),
            ),
          )
        : null;

    const rows = parsed.items.map((item, i) => {
      const box = el("input", { type: "checkbox", dataset: { index: i } });
      boxes.push({ item, box });
      const kind = el(
        "select",
        { onchange: (e) => (item.kind = e.target.value), disabled: item.kind === "collect" },
        Object.entries(KIND_LABELS)
          .filter(([k]) => (item.kind === "collect") === (k === "collect"))
          .map(([k, l]) => el("option", { value: k, selected: k === item.kind }, l)),
      );
      const row = el(
        "label.propers-row",
        {},
        box,
        kind,
        el("span.propers-what", {}, item.kind === "collect" ? `${item.text.slice(0, 90)}…` : item.citation),
        item.variant ? el("span.badge", {}, item.variant) : null,
        item.alternative ? el("span.badge", {}, "or") : null,
      );
      if (item.kind !== "psalm") return row;
      if (!item.verses?.length) {
        return el(
          "div.propers-psalm",
          {},
          row,
          el("p.warn-note.propers-psalm-opts", {}, "No Prayer Book verses for this one. It will be added as a title slide; paste the text in the Editor (Psalm layout)."),
        );
      }
      // Psalm: verses become slides; optional antiphon.
      const antiphon = el("input.antiphon", {
        placeholder: "Antiphon (optional): sung by all at the start and end",
        oninput: (e) => (item.antiphon = e.target.value.trim() || null),
      });
      const every = el(
        "select",
        { onchange: (e) => (item.antiphon_every = Number(e.target.value)) },
        [[0, "start & end"], [2, "+ every 2 verses"], [4, "+ every 4 verses"], [6, "+ every 6 verses"]].map(([v, l]) =>
          el("option", { value: v }, l),
        ),
      );
      return el(
        "div.propers-psalm",
        {},
        row,
        el(
          "div.propers-psalm-opts",
          {},
          el("span.muted.small", {}, `${item.verses.length} verses → ${Math.ceil(item.verses.length / 2)} slides, choir plain / people bold`),
          antiphon,
          every,
        ),
      );
    });
    applyChoice();
    results.replaceChildren(
      el(
        "div.propers-top",
        {},
        parsed.day ? el("strong", {}, parsed.day) : el("span"),
        el("span.spacer"),
        picker("Collect", rites, "rite", "propers.rite"),
        picker("Readings", tracks, "track", "propers.track"),
      ),
      ...rows,
    );
  };

  // ---- from the lectionary ----
  const date = el("input", { type: "date", value: svc?.date ?? nextSunday() });
  const observance = el("select.observance");
  const dayInfo = el("span.muted.small");
  const load = async (which) => {
    if (!date.value) return;
    const dp = await call("lectionary_propers", { date: date.value, observance: which ?? null });
    if (!dp) return;
    dayInfo.textContent = `${dp.day.name} · Year ${dp.day.year}${dp.day.proper ? ` · Proper ${dp.day.proper}` : ""}`;
    observance.replaceChildren(
      ...(dp.observance ? [] : [el("option", { value: "", selected: true }, "— choose an observance —")]),
      ...dp.observances.map((o) => el("option", { value: o, selected: o === dp.observance }, o)),
    );
    showItems(
      { day: dp.title ?? dp.day.name, items: dp.items },
      dp.observance ? "This observance has no collect or readings in the lectionary." : "No Sunday or holy day on this date: choose an observance (a holy day, the Common of Saints, a lesser feast).",
    );
  };
  date.addEventListener("change", () => load());
  observance.addEventListener("change", () => load(observance.value || null));
  const lectionaryPane = el(
    "div.propers-pane",
    {},
    el(
      "div.propers-when",
      {},
      el("label.field.inline", {}, el("span", {}, "Date"), date),
      el("label.field.inline.grow", {}, el("span", {}, "Observance"), observance),
    ),
    dayInfo,
  );

  // ---- the Daily Office (Morning and Evening Prayer) ----
  const OFFICE_KINDS = { psalm: "Psalm", lesson: "Lesson", canticle: "Canticle", collect: "Collect" };
  let office = null; // { date, office, items } shown in the Daily Office pane
  // An Office service's own kind wins over the last one used here.
  const officeDefault =
    svc?.liturgy === "Evening Prayer" ? "evening" : svc?.liturgy === "Morning Prayer" ? "morning" : recall("propers.office", "morning");
  const officeDate = el("input", { type: "date", value: svc?.date ?? nextSunday() });
  const officeWhich = el(
    "select",
    {},
    [["morning", "Morning Prayer"], ["evening", "Evening Prayer"]].map(([v, l]) =>
      el("option", { value: v, selected: v === officeDefault }, l),
    ),
  );
  const officeInfo = el("span.muted.small");
  const loadOffice = async () => {
    if (!officeDate.value) return;
    const which = officeWhich.value;
    const dp = await call("daily_office_propers", { date: officeDate.value, office: which });
    if (!dp) return;
    office = { date: officeDate.value, office: which, items: dp.items };
    officeInfo.textContent = dp.info;
    results.replaceChildren(
      el("div.propers-top", {}, el("strong", {}, dp.title)),
      ...dp.items.map((item, i) =>
        el(
          "label.propers-row",
          {},
          el("input", { type: "checkbox", checked: !item.alternative, dataset: { index: i } }),
          el("span.muted.small", {}, OFFICE_KINDS[item.kind] ?? item.kind),
          el("span.propers-what", {}, item.kind === "lesson" ? `${item.title}: ${item.citation}` : item.title),
          item.alternative ? el("span.badge", {}, "or") : null,
        ),
      ),
    );
  };
  officeDate.addEventListener("change", loadOffice);
  officeWhich.addEventListener("change", () => {
    remember("propers.office", officeWhich.value);
    loadOffice();
  });
  const officePane = el(
    "div.propers-pane",
    { hidden: true },
    el(
      "div.propers-when",
      {},
      el("label.field.inline", {}, el("span", {}, "Date"), officeDate),
      el("label.field.inline", {}, el("span", {}, "Office"), officeWhich),
    ),
    officeInfo,
    el("p.muted.small", {}, "The Daily Office Lectionary (BCP 934): Year One begins at Advent before an odd-numbered year. Evening Prayer before a Sunday or holy day has the eve's lessons and the next day's collect."),
  );

  // ---- from a pasted page ----
  const text = el("textarea.propers-text", {
    placeholder:
      "On the lectionary page for the day, select everything (⌘A), copy (⌘C), and paste here (⌘V).\n\nThe app finds the day, the collect and the scripture citations.",
  });
  const pastePane = el(
    "div.propers-pane",
    { hidden: true },
    text,
    el(
      "div.modal-actions.left",
      {},
      el("button", { onclick: async () => showItems(await call("parse_propers", { text: text.value }), "No collect or scripture citations found in that text.") }, "Find readings & collect"),
    ),
  );
  let current = "lectionary";
  const mode = (m) => {
    current = m;
    lectionaryPane.hidden = m !== "lectionary";
    officePane.hidden = m !== "office";
    pastePane.hidden = m !== "paste";
    tabs.querySelectorAll("button").forEach((b) => b.classList.toggle("active", b.dataset.mode === m));
    results.replaceChildren();
    parsed = null;
    office = null;
    if (m === "lectionary") load(observance.value || null);
    if (m === "office") loadOffice();
  };
  const tabs = el(
    "div.seg.propers-modes",
    {},
    el("button.active", { dataset: { mode: "lectionary" }, onclick: () => mode("lectionary") }, "Lectionary"),
    el("button", { dataset: { mode: "office" }, onclick: () => mode("office") }, "Daily Office"),
    el("button", { dataset: { mode: "paste" }, onclick: () => mode("paste") }, "Paste a page"),
  );

  const close = () => overlay.remove();
  const addChosen = async () => {
    if (current === "office" ? !office : !parsed) return;
    if (!app.service) return toast("Open a service first (☰ Services).", "warn");
    const picks = [...results.querySelectorAll("input[type=checkbox]")].filter((c) => c.checked).map((c) => Number(c.dataset.index));
    if (!picks.length) return;
    const ids =
      current === "office"
        ? await call("add_daily_office", { date: office.date, office: office.office, picks, after: insertionPoint() })
        : await call("add_propers", { items: picks.map((i) => parsed.items[i]), day: parsed.day ?? null, after: insertionPoint() });
    if (ids?.length) {
      app.select(ids[0]);
      toast(`Added ${ids.length} item${ids.length === 1 ? "" : "s"} to the service`);
      close();
    }
  };

  const overlay = el(
    "div.modal-overlay",
    { onmousedown: (e) => e.target === overlay && close() },
    el(
      "div.modal.wide",
      {},
      el("div.propers-head", {}, el("h3", {}, "Propers", helpLink("Library-and-Media#propers")), tabs),
      el(
        "p.muted.small",
        {},
        "The Collect of the Day (Rite I or II), the readings and the psalm (verses from the Prayer Book) for a date, or the psalms, lessons and canticles of Morning or Evening Prayer. Tick the items to add; they go after the selected cue.",
      ),
      lectionaryPane,
      officePane,
      pastePane,
      results,
      el("div.modal-actions", {}, el("button", { onclick: close }, "Cancel"), el("button.primary", { onclick: addChosen }, "Add to service")),
    ),
  );
  document.body.append(overlay);
  load();
}
