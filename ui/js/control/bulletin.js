// EpiscoBulletin's Bulletin, Script and Website tabs: a live preview of the
// printed bulletin (half-letter pages), the officiant's script and the
// bulletin for the parish website, built by the app from the open service,
// with Export to Word (Copy for Squarespace for the website). Clicking an
// item in the preview selects it; the bar above sets how it appears there
// (each has its own choices; the website's start as the bulletin's).
//
// The text can be edited in place, like a word processor: each printed line
// knows the line of the item it came from (data-src="block:line"), and an
// edit is written back to the item, so the slides change with it.

import { assetUrl, listen } from "/js/bridge.js";
import { HONORIFICS, app, call, debounce, el, tabbed, toast, helpLink } from "/js/control/util.js";
import { editMusic, musicStyle, musicText, needsNaming } from "/js/control/prelude.js";
import { undoButtons } from "/js/control/undo.js";
import { DAYS, regularEditor } from "/js/control/regular.js";
import { openTodo, todoDeck, todoParish, todoTime } from "/js/control/todo.js";
import { openPrayerList, prayerSettingsPane, prayerTodo } from "/js/control/prayerlist.js";
import { paginate } from "/js/control/pages.js";
import { fitCoverCaption, fitCoverPicture } from "/js/cover.js";
import { loadFonts } from "/js/docfonts.js";
import { parishFonts, serviceFonts } from "/js/control/fonts.js";
import { serviceSettings } from "/js/control/looks.js";
import { COVER_LAYOUTS, addCoverButton, addCoverWords } from "/js/control/cover.js";

const STYLES = [
  ["reference", "Reference line", "Title, opening words and page or hymn number"],
  ["full", "Full text", "Every word, the people's parts in bold"],
  ["responses", "Responses only", "The title and just what the people say, each with its short cue line"],
  ["title", "Title only", "Just the title"],
  ["hidden", "Left out", "Not in the bulletin"],
];

// Each document's choice for an item: where it is kept, and its words.
const KINDS = {
  bulletin: { style: "style", usual: "default", set: "set_cue_bulletin", where: "In the bulletin:", out: "Not in the bulletin" },
  script: { style: "script", usual: "script_default", set: "set_cue_script", where: "In the script:", out: "Not in the script" },
  web: { style: "web", usual: "web_default", set: "set_cue_web", where: "On the website:", out: "Not on the website" },
};

/** EpiscoBulletin: brings the Bulletin, the app's main screen, to the front. */
export function showBulletin() {
  document.querySelector('.tabs button[data-tab="bulletin"]')?.click();
}

// The header's lines, typed into for this service (bulletin.rs CoverLine).
const COVER_LINES = [
  ["above", ".cover-above"],
  ["title", "h1"],
  ["day", ".day"],
  ["when", ".when"],
  ["caption", ".cover-caption"],
];
/** Those that can be left out, and have as many lines as are typed. */
const freeLine = (line) => line === "above" || line === "caption";

/** Makes a line of the header one to type into. */
function editCover(n, line) {
  n.classList.add("ed-cover");
  n.dataset.cover = line;
  n.title = freeLine(line) ? "Click to change it. Clear it to take it off." : "Click to change it for this service. Clear it to go back to the usual words.";
  n.contentEditable = "true";
  n.spellcheck = true;
  n.dataset.orig = n.innerHTML;
}

/** A new line in the header, with the caret in it; gone again if nothing
 *  is typed (the page is drawn again on leaving it). */
function beginCover(n, line) {
  editCover(n, line);
  n.dataset.typed = "1";
  n.focus();
}

/** The Service tab beside the bulletin, open at a section of the service's
 *  settings ("service", "texts", "music", "bulletin" or "screens"). */
export async function showServiceTab(section) {
  showBulletin();
  const v = views.bulletin;
  if (!v) return;
  await v.settings.show(app.service, (await call("parish_get")) ?? {});
  v.tabs.show("service");
  v.settings.open(section);
}

const views = {};
let styles = new Map(); // cue id → {style, default}

function makeView(kind) {
  const host = document.getElementById(`${kind}-view`);
  if (!host) return null;
  const time = el("input", {
    type: "time",
    title: "When the service starts, for the cover",
    onchange: () => call("set_service_time", { time: time.value || null }),
  });
  // How the clicked item appears: a bar over the item itself.
  const item = el("div.doc-item-bar", { hidden: true });
  const page = el("div.doc-page");
  const scroll = el("div.doc-scroll", {}, page);
  const todo = el("div.doc-todo");
  const web = kind === "web";
  const exportLabel = "Copy for Squarespace";
  const paper =
    kind === "bulletin"
      ? el(
          "select.doc-paper",
          {
            title: "The sheet this service's bulletin is printed on, folded in half (the parish's usual one is in Parish details)",
            onchange: async () => {
              const info = await call("parish_get");
              // The parish's own paper: no choice of this service's.
              await call("set_service_paper", { paper: paper.value === (info?.paper ?? "tabloid") ? null : paper.value });
            },
          },
          // (Folded in half, all of them: the title says so.)
          [["tabloid", "11 × 17"], ["legal", "8½ × 14"], ["letter", "8½ × 11"]].map(([v, l]) => el("option", { value: v }, l)),
        )
      : null;
  const fonts = kind === "bulletin" ? serviceFonts() : null;
  const toolbar = el(
    "div.doc-toolbar",
    {},
    el("label.field.inline", {}, el("span", {}, "Service time"), time),
    paper
      ? el("label.field.inline", {}, el("span", {}, "Paper"), paper)
      : el(
          "span.muted.small",
          {},
          web ? "For the parish website. Choices here don't change the printed bulletin." : "Every word, with rubrics in red.",
        ),
    el(
      "div.seg.doc-format",
      { title: "Click into any text to edit it. Changes go into the item itself, so the slides change too." },
      el("button", { onmousedown: (e) => e.preventDefault(), onclick: () => document.execCommand("bold"), title: "Bold (Ctrl/⌘ B)" }, el("b", {}, "B")),
      el("button", { onmousedown: (e) => e.preventDefault(), onclick: () => document.execCommand("italic"), title: "Italic (Ctrl/⌘ I)" }, el("i", {}, "I")),
    ),
    ...undoButtons(),
    el("span.spacer"),
    el("button.reading-texts", { onclick: () => openReadings(), title: "Paste the scripture text of each reading (NRSV or NRSVue)" }, "Reading texts…"),
    el("button", { onclick: () => openPrayerList(), title: "The names read in the Prayers of the People" }, "Prayer list…"),
    el("button", { onclick: openParish, title: "Name, logo, address, welcome and licence notice for the cover and back page" }, "Parish details…"),
    web
      ? el(
          "button.primary",
          { onclick: () => copyWeb(), title: "Copy the website bulletin, to paste into a Squarespace Code Block" },
          `⧉ ${exportLabel}`,
        )
      : downloadMenu(kind),
  );
  page.addEventListener("click", (e) => {
    // The Prelude's or Postlude's line (or the place for it).
    const lone = e.target.closest(".entry:not([data-cue])");
    const piece = lone && /^\s*(Prelude|Postlude)\b/.exec(lone.textContent)?.[1];
    if (piece) return editMusic(piece.toLowerCase());
    const missing = e.target.closest(".missing");
    const entry = e.target.closest("[data-cue]");
    if (entry) app.select(entry.dataset.cue);
    if (missing && entry) openReadings(entry.dataset.cue);
  });
  // Beside the bulletin, what is left to do, the service's settings and the
  // fonts, a tab each.
  const settings = kind === "bulletin" ? serviceSettings() : null;
  const tabs = fonts && tabbed([["todo", "To do", todo], ["service", "Service", settings.panel], ["font", "Font", fonts.panel]]);
  host.replaceChildren(toolbar, el("div.doc-body", {}, scroll, el("aside.doc-side", {}, tabs?.bar, todo, settings?.panel, fonts?.panel)));
  const v = { kind, host, time, paper, fonts, settings, tabs, item, page, scroll, todo, todoTab: tabs?.bar.firstElementChild, stale: true, editing: null, pending: false };
  // The printed pages' breaks (not the website's, which has none).
  v.repage = web
    ? () => {}
    : debounce(() => {
        // The breaks are taken away and put back: the view stays where it is.
        const top = scroll.scrollTop;
        paginate(page, kind);
        scroll.scrollTop = top;
      }, 150);
  wireEditing(v);
  // Typing moves the breaks; so does a picture once it has loaded.
  page.addEventListener("input", () => v.repage());
  page.addEventListener("load", () => v.repage(), true);
  views[kind] = v;
  return v;
}

const visible = (v) => document.getElementById(`tab-${v.kind}`)?.classList.contains("active");

/** Draws the document again. Done once it is up to date: if another drawing
 *  began meanwhile, once that one is done. */
function refresh(v) {
  const drawn = draw(v);
  if (v) v.latest = drawn;
  return drawn;
}

/** The pictures already loaded go into the new page `made` in place of the
 *  same ones there: loaded again, they would have no height at first, and the
 *  page would jump. */
function keepPictures(page, made) {
  const old = new Map();
  for (const img of page.querySelectorAll("img[data-path]")) {
    if (img.complete && !img.naturalWidth) continue; // did not load: try again
    const key = img.dataset.path;
    if (!old.has(key)) old.set(key, []);
    old.get(key).push(img);
  }
  for (const img of made.querySelectorAll("img[data-path]")) {
    const url = assetUrl(null, img.dataset.path);
    const kept = old.get(img.dataset.path)?.shift();
    if (kept?.getAttribute("src") !== url) {
      img.src = url;
      continue;
    }
    for (const a of [...kept.attributes]) if (a.name !== "src") kept.removeAttribute(a.name);
    for (const a of img.attributes) kept.setAttribute(a.name, a.value);
    img.replaceWith(kept);
  }
}

async function draw(v) {
  if (!v) return;
  if (!visible(v)) {
    v.stale = true;
    return;
  }
  v.stale = false;
  const mine = (v.drawing = (v.drawing ?? 0) + 1);
  // Never redraw under someone's cursor: wait until they leave the line.
  if (v.editing && v.page.contains(v.editing)) {
    v.pending = true;
    return;
  }
  v.editing = null;
  v.pending = false;
  const s = app.service;
  if (document.activeElement !== v.time) v.time.value = s?.time ?? "";
  v.time.disabled = !s;
  if (!s) {
    v.fonts?.show(null, {});
    v.settings?.show(null, {});
    v.page.replaceChildren(el("p.doc-empty", {}, "Open or start a service to see its bulletin."));
    renderItem();
    return;
  }
  const [html, list] = await Promise.all([call("bulletin_html", { kind: v.kind }), call("bulletin_styles")]);
  if (list) styles = new Map(list.map((x) => [x.id, x]));
  showMissing();
  renderTodo(v);
  if (html == null) return;
  // Its fonts first, or it would be measured in others.
  const made = document.createElement("div");
  made.innerHTML = html;
  await loadFonts(made.querySelector("article.doc"));
  if (mine !== v.drawing) return v.latest;
  if (v.editing && v.page.contains(v.editing)) {
    v.pending = true;
    return;
  }
  const top = v.scroll.scrollTop;
  keepPictures(v.page, made);
  v.page.replaceChildren(...made.childNodes);
  fitCoverPicture(v.page);
  fitCoverCaption(v.page);
  // A prelude or postlude not named yet, or left out: its place, to fill
  // in or bring back (only here, not in the Word file).
  const entries = v.page.querySelectorAll("section.entry");
  if (entries.length && !app.readonly) {
    const place = (which) => {
      const label = which === "prelude" ? "Prelude" : "Postlude";
      const hidden = musicStyle(which) === "hidden";
      if (!hidden && !needsNaming(which)) return null;
      return el(
        `section.entry.reference.prelude-missing.${which}-missing`,
        { title: hidden ? `Left out of the bulletin: click to change` : `Click to add the ${label.toLowerCase()}'s title and composer` },
        el(
          "p.line",
          {},
          el("span.lead", {}, el("b", {}, label), " "),
          el("span.missing", {}, hidden ? `Left out of the bulletin${musicText(which) ? ` (${musicText(which)})` : ""}` : "Add the title and composer"),
        ),
      );
    };
    const pre = place("prelude");
    if (pre) entries[0].before(pre);
    const post = place("postlude");
    if (post) entries[entries.length - 1].after(post);
  }
  if (!app.readonly) {
    if (v.kind === "bulletin") {
      addCoverButton(v.page);
      addCoverWords(v.page, beginCover);
    }
    for (const [line, at] of COVER_LINES) {
      const n = v.page.querySelector(`header.cover ${at}`);
      if (n) editCover(n, line);
    }
    for (const n of v.page.querySelectorAll(".ed, .entry[data-cue] .ed-title")) {
      // The Prelude (no item of its own) is set in Service settings.
      if (!n.closest("[data-cue]")) continue;
      // The Prayer Book's own text is not edited here (make a parish version).
      if (styles.get(n.closest("[data-cue]")?.dataset.cue)?.protected) {
        n.title = "The Prayer Book's text: to change it, make a parish version in the Editor.";
        continue;
      }
      n.contentEditable = "true";
      n.spellcheck = true;
      n.dataset.orig = n.innerHTML;
    }
  }
  v.page.append(v.item);
  if (v.kind !== "web") paginate(v.page, v.kind);
  v.scroll.scrollTop = top;
  markSelected(v, false);
  renderItem();
}

/** What is still to do before Sunday, beside the page; each opens the place to do it. */
async function renderTodo(v) {
  const s = app.service;
  const titled = (title) => {
    if (v.todoTab) v.todoTab.textContent = title;
    return v.todoTab ? null : el("h4", {}, title);
  };
  if (!s) {
    titled("To do");
    return v.todo.replaceChildren();
  }
  const parish = (await call("parish_get")) ?? {};
  v.fonts?.show(s, parish);
  v.settings?.show(s, parish);
  if (v.paper && document.activeElement !== v.paper) v.paper.value = s.paper ?? parish.paper ?? "tabloid";
  const items = [];
  // Each line opens a small pop-up with just what it needs (todo.js).
  if (!parish.name) items.push(["Add the parish's name, logo and details", () => todoParish()]);
  if (!s.time) items.push(["Set the service time (for the cover)", () => todoTime()]);
  if (s.cues.some((c) => c.content.kind === "announcements") && !s.announcements_deck) {
    items.push(["Add the announcements' Google Slides link", () => todoDeck()]);
  }
  if (needsNaming("prelude")) items.push(["Name the prelude", () => editMusic("prelude")]);
  for (const c of s.cues) {
    const t = styles.get(c.id)?.todo;
    if (!t) continue;
    items.push([
      `${c.title}: ${t[0].toLowerCase()}${t.slice(1)}`,
      () => {
        app.select(c.id);
        openTodo(c, styles.get(c.id));
      },
    ]);
  }
  if (needsNaming("postlude")) items.push(["Name the postlude", () => editMusic("postlude")]);
  // The names read in the Prayers of the People (prayerlist.js).
  const prayers = await prayerTodo();
  if (prayers) items.push(prayers);
  const title = titled(items.length ? `To do (${items.length})` : "To do");
  v.todo.replaceChildren(
    ...(title ? [title] : []),
    items.length
      ? el("ul", {}, items.map(([text, go]) => el("li", {}, el("button.link", { onclick: go }, text))))
      : el("p.muted.small", {}, "Nothing left to do ✓"),
  );
}

// ---------- editing in place ----------

/** The text of an edited line as spans, with bold and italic. */
export function domSpans(node, fmt = { bold: false, italic: false }, out = []) {
  for (const n of node.childNodes) {
    if (n.nodeType === Node.TEXT_NODE) {
      if (n.nodeValue) out.push({ text: n.nodeValue, ...fmt });
    } else if (n.nodeType === Node.ELEMENT_NODE) {
      if (n.tagName === "BR") {
        out.push({ text: " ", ...fmt });
        continue;
      }
      const weight = n.style?.fontWeight ?? "";
      const bold = (fmt.bold || /^(B|STRONG)$/.test(n.tagName) || /bold|[6-9]00/.test(weight)) && weight !== "normal";
      const italic = (fmt.italic || /^(I|EM)$/.test(n.tagName) || n.style?.fontStyle === "italic") && n.style?.fontStyle !== "normal";
      domSpans(n, { bold, italic }, out);
    }
  }
  return out;
}

/** A header line's words, with its line breaks (a caption's, or those above the picture). */
export function coverText(node) {
  return [...node.childNodes].map((n) => (n.nodeType === Node.TEXT_NODE ? n.nodeValue : n.tagName === "BR" ? "\n" : coverText(n))).join("");
}

/** Where a line came from: its item and its block / line in the item, or
 *  which of the header's lines it is. */
function origin(node) {
  if (node.dataset.cover) return { cover: node.dataset.cover };
  const cue = node.closest("[data-cue]")?.dataset.cue;
  if (!cue) return null;
  if (node.classList.contains("ed-title")) return { cue, title: true };
  const [block, line] = (node.dataset.src ?? "").split(":");
  return { cue, block: Number(block), line: line === undefined ? null : Number(line) };
}

const caretOffset = (node) => {
  const sel = getSelection();
  if (!sel.rangeCount) return 0;
  const r = document.createRange();
  r.selectNodeContents(node);
  r.setEnd(sel.getRangeAt(0).startContainer, sel.getRangeAt(0).startOffset);
  // Leading spaces are not shown, so the caret after them is at the start.
  return r.toString().trimStart().length;
};

/** Puts the caret `offset` characters into the line `src` of item `cue`. */
function focusAt(v, cue, src, offset) {
  const node = v.page.querySelector(`[data-cue="${CSS.escape(cue)}"] [data-src="${src}"]`);
  if (!node) return;
  // Only as far as needed to see it.
  node.focus({ preventScroll: true });
  node.scrollIntoView({ block: "nearest" });
  const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
  let left = offset;
  let t;
  while ((t = walker.nextNode())) {
    if (left <= t.nodeValue.length) {
      getSelection().collapse(t, left);
      return;
    }
    left -= t.nodeValue.length;
  }
  getSelection().collapse(node, node.childNodes.length);
}

/** Saves a line if it changed. */
async function commit(node) {
  if (!node || node.innerHTML === node.dataset.orig) return true;
  const o = origin(node);
  if (!o) return true;
  node.dataset.orig = node.innerHTML;
  if (o.cover) {
    node.dataset.typed = "1";
    return (await call("bulletin_set_cover_line", { line: o.cover, text: coverText(node) })) !== undefined;
  }
  if (o.title) return (await call("bulletin_set_title", { id: o.cue, title: node.textContent })) !== undefined;
  const edit = { action: "set", spans: domSpans(node) };
  return (await call("bulletin_edit", { id: o.cue, block: o.block, line: o.line, edit })) !== undefined;
}

/** A change that adds or removes lines: save, redraw, put the caret back. */
async function restructure(v, node, edit, focus) {
  const o = origin(node);
  node.dataset.orig = node.innerHTML; // saved by this edit
  v.editing = null;
  const ok = (await call("bulletin_edit", { id: o.cue, block: o.block, line: o.line, edit })) !== undefined;
  await refresh(v);
  if (ok && focus) focusAt(v, o.cue, focus.src, focus.offset);
}

function wireEditing(v) {
  const page = v.page;
  const editable = (t) => t?.closest?.(".ed[contenteditable=true], .ed-title[contenteditable=true], .ed-cover[contenteditable=true]");
  const autosave = debounce((n) => commit(n), 1200);
  page.addEventListener("focusin", (e) => {
    const n = editable(e.target);
    if (n) v.editing = n;
  });
  page.addEventListener("focusout", async (e) => {
    const n = editable(e.target);
    if (!n) return;
    autosave.cancel();
    // Moving straight to another line: keep the page as it is until the
    // editing stops, so the line being clicked is not redrawn away.
    const next = editable(e.relatedTarget);
    if (v.editing === n) v.editing = next && page.contains(next) ? next : null;
    await commit(n);
    // The header as it now is: a line cleared has its usual words again.
    if (n.dataset.typed) v.pending = true;
    if (v.pending && !v.editing) refresh(v);
  });
  page.addEventListener("input", (e) => {
    const n = editable(e.target);
    if (n) autosave(n);
  });
  page.addEventListener("paste", (e) => {
    if (!editable(e.target)) return;
    e.preventDefault();
    const text = (e.clipboardData?.getData("text/plain") ?? "").replace(/\s*\n\s*/g, " ");
    document.execCommand("insertText", false, text);
  });
  page.addEventListener("keydown", async (e) => {
    const n = editable(e.target);
    if (!n) return;
    const o = origin(n);
    if (e.key === "Escape") {
      n.innerHTML = n.dataset.orig;
      n.blur();
      return;
    }
    if (e.key === "Enter") {
      e.preventDefault();
      if (freeLine(o.cover)) return document.execCommand("insertLineBreak");
      if (o.cover || o.title || o.line == null) return n.blur();
      autosave.cancel();
      // Split the line at the caret: the rest becomes a new line after it.
      const sel = getSelection();
      const r = sel.getRangeAt(0);
      r.deleteContents();
      const tail = document.createRange();
      tail.setStart(r.startContainer, r.startOffset);
      tail.setEnd(n, n.childNodes.length);
      const holder = document.createElement("span");
      holder.append(tail.extractContents());
      // Like a word processor: no stray space at the end of the line or the
      // start of the new one.
      const trim = (spans, end) => {
        const out = spans.map((x) => ({ ...x }));
        while (out.length) {
          const x = end ? out[out.length - 1] : out[0];
          x.text = end ? x.text.trimEnd() : x.text.trimStart();
          if (x.text) break;
          end ? out.pop() : out.shift();
        }
        return out;
      };
      const edit = { action: "split", spans: trim(domSpans(n), true), rest: trim(domSpans(holder), false) };
      await restructure(v, n, edit, { src: `${o.block}:${o.line + 1}`, offset: 0 });
      return;
    }
    if (e.key === "Backspace" && o.line != null && getSelection().isCollapsed && caretOffset(n) === 0) {
      e.preventDefault();
      autosave.cancel();
      await commit(n);
      // The first line of a slide's part: takes away an empty line before it.
      if (o.line === 0) return restructure(v, n, { action: "join_previous" }, { src: `${o.block}:0`, offset: 0 });
      const prev = page.querySelector(`[data-cue="${CSS.escape(o.cue)}"] [data-src="${o.block}:${o.line - 1}"]`);
      await restructure(v, n, { action: "join_previous" }, { src: `${o.block}:${o.line - 1}`, offset: prev?.textContent.length ?? 0 });
    }
  });
}

function markSelected(v, scroll) {
  for (const n of v.page.querySelectorAll(".entry.selected")) n.classList.remove("selected");
  const n = app.selectedId && v.page.querySelector(`[data-cue="${CSS.escape(app.selectedId)}"]`);
  if (!n) return;
  n.classList.add("selected");
  if (scroll) n.scrollIntoView({ block: "nearest" });
}

/** "Reading texts…" turns gold while a reading still has no text. */
function showMissing() {
  const n = [...styles.values()].filter((x) => x.needs_text).length;
  for (const b of document.querySelectorAll(".doc-toolbar .reading-texts")) {
    b.classList.toggle("warn", n > 0);
    b.textContent = n ? `Reading texts… (${n} to add)` : "Reading texts…";
  }
}

/**
 * The scripture text of each reading. With the parish's Bible file imported
 * (once, into the library folder) readings fill in from their citations;
 * otherwise "Open" shows the passage in the browser to copy and paste.
 * `focus`: a cue id to start at.
 */
export async function openReadings(focus = null) {
  if (!app.service) return toast("Open a service first.", "warn");
  const version = el(
    "select",
    { onchange: () => render() },
    [["NRSVue", "NRSVue (Updated Edition, 2021)"], ["NRSV", "NRSV (1989)"]].map(([v, l]) =>
      el("option", { value: v, selected: v === (app.service?.bible ?? "NRSVue") }, l),
    ),
  );
  const fileBox = el("div.bible-file");
  const list = el("div.reading-list");
  let rows = [];

  const fillFrom = async (ids, replace = false) => {
    const r = await call("reading_fill", { ids, version: version.value, replace });
    if (!r) return;
    if (r.filled) toast(`${r.filled} reading${r.filled === 1 ? "" : "s"} filled in from the ${version.value} Bible file`);
    for (const f of r.failed) toast(f, "warn");
    if (!r.filled && !r.failed.length) toast("Nothing to fill: the readings already have their text.");
    await render();
  };

  const importFile = async () => {
    const path = await call("bible_pick_file");
    if (!path) return;
    const books = await call("bible_import", { path, version: version.value });
    if (books == null) return;
    toast(`${version.value} Bible file imported (${books} books). New readings now fill in by themselves.`);
    await render();
    if ([...styles.values()].some((x) => x.needs_text)) await fillFrom(null);
  };

  async function render() {
    const [list_, bibles] = await Promise.all([call("bulletin_styles"), call("bible_status")]);
    styles = new Map((list_ ?? []).map((x) => [x.id, x]));
    showMissing();
    const have = (bibles ?? []).find((b) => b.version === version.value);
    const readings = (app.service?.cues ?? []).filter((c) => styles.get(c.id)?.reading);
    const missing = readings.filter((c) => styles.get(c.id)?.needs_text).length;
    fileBox.replaceChildren(
      have
        ? el(
            "div.bible-file-row",
            {},
            el("span", {}, `✓ ${version.value} Bible file in the library folder (${have.books} books). Readings fill in from their citations.`),
            el("span.spacer"),
            missing ? el("button.primary", { onclick: () => fillFrom(null) }, `Fill ${missing} missing reading${missing === 1 ? "" : "s"}`) : null,
            el("button", { onclick: importFile, title: "Replace the file" }, "Replace file…"),
          )
        : el(
            "div.bible-file-row",
            {},
            el(
              "span.small",
              {},
              `No ${version.value} Bible file yet. If the parish has the ${version.value} text as a JSON file, import it once: it is copied into the parish library folder and every reading fills in from its citation. Otherwise paste each reading below.`,
            ),
            el("button.primary", { onclick: importFile }, "Import Bible file…"),
          ),
    );
    rows = readings.map((c) => {
      const info = styles.get(c.id);
      const citation = info.citation ?? "";
      const status = el("span.small" + (info.needs_text ? ".warn-text" : ".muted"), {}, info.needs_text ? "Text not added" : `✓ ${info.bible ?? "text"} added`);
      const paste = el("textarea.reading-paste", {
        rows: 2,
        placeholder: citation ? `Or paste ${citation} here. Headings, footnotes and the copyright line are removed, and verse numbers are not printed.` : "This reading has no citation.",
        disabled: !citation,
      });
      const apply = async () => {
        if (!paste.value.trim()) return toast("Paste the reading first.", "warn");
        const n = await call("reading_set_text", { id: c.id, text: paste.value, version: version.value, words: 40 });
        if (n != null) {
          toast(`${c.title}: text added`);
          await render();
        }
      };
      return el(
        "div.reading-item",
        { dataset: { cue: c.id } },
        el(
          "div.reading-item-head",
          {},
          el("b", {}, c.title),
          el("span", {}, citation || "—"),
          status,
          el("span.spacer"),
          have && citation
            ? el("button", { onclick: () => fillFrom([c.id], true), title: "Take the text from the Bible file" }, info.needs_text ? "Fill" : "Refill")
            : null,
          el("button", { disabled: !citation, onclick: () => call("open_passage", { citation, version: version.value }) }, "Open ↗"),
          el("button", { disabled: !citation, onclick: apply }, "Use pasted"),
        ),
        paste,
      );
    });
    list.replaceChildren(...(rows.length ? rows : [el("p.muted", {}, "This service has no readings yet. Add the propers from the Library.")]));
  }

  const overlay = el(
    "div.modal-overlay",
    { onmousedown: (e) => e.target === overlay && overlay.remove() },
    el(
      "div.modal.wide",
      {},
      el("h3", {}, "Reading texts", helpLink("Bulletin-and-Script#reading-texts")),
      el(
        "p.muted.small",
        {},
        "The NRSV and NRSVue are copyright the National Council of Churches, so the app does not include their text. The text appears in the bulletin, the script and on the slides.",
      ),
      el("label.field.inline", {}, el("span", {}, "Bible"), version),
      fileBox,
      list,
      el("div.modal-actions", {}, el("button", { onclick: () => overlay.remove() }, "Done")),
    ),
  );
  document.body.append(overlay);
  await render();
  const start = rows.find((r) => r.dataset.cue === focus) ?? rows.find((r) => styles.get(r.dataset.cue)?.needs_text) ?? rows[0];
  start?.scrollIntoView({ block: "nearest" });
}

/** The bar for the selected item: how it appears in the bulletin or on the
 *  website (in the script, a hymn's: its words, a picture of it, its line,
 *  or left out). */
function renderItem() {
  for (const v of Object.values(views)) renderItemIn(v);
}

function renderItemIn(v) {
  if (!v) return;
  const script = v.kind === "script";
  const k = KINDS[v.kind];
  const cue = app.selectedCue();
  const entry = cue && v.page.querySelector(`.entry[data-cue="${CSS.escape(cue.id)}"]`);
  const info = cue && styles.get(cue.id);
  // An item left out has no place on the page: its bar stays in view so it
  // can be brought back.
  const leftOut = cue && !entry && info?.[k.style] === "hidden";
  v.item.hidden = !(entry || leftOut) || app.readonly || (script && cue?.category !== "hymn");
  // Room made for the bar above the first item, the last time.
  const roomy = [...v.page.querySelectorAll(".entry:not([data-cue])")].filter((p) => p.style.marginBottom);
  for (const p of roomy) p.style.marginBottom = "";
  if (v.item.hidden) {
    if (roomy.length && v.kind !== "web") paginate(v.page, v.kind);
    return;
  }
  const current = info?.[k.style] ?? "full";
  const usual = info?.[k.usual];
  // The website's usual is every word (crates/episco-core/src/bulletin.rs,
  // `web_default`).
  const usualNote = v.kind === "web" ? " (the usual on the website: in full)" : " (the usual for this item)";
  const seg = el(
    "div.seg.doc-styles",
    {},
    STYLES.map(([key, label, tip]) =>
      el(
        "button" + (key === current ? ".active" : "") + (usual === key ? ".usual" : ""),
        {
          title: tip.replace("Not in the bulletin", k.out) + (usual === key ? usualNote : ""),
          onclick: async () => {
            const style = key === usual ? null : key;
            await call(k.set, { id: cue.id, style });
          },
        },
        label,
      ),
    ),
  );
  const edit = el(
    "button.doc-item-edit",
    { title: "Open this item in the Editor: all its words, pictures and music", onclick: () => document.querySelector('.tabs button[data-tab="editor"]')?.click() },
    "Edit item…",
  );
  const where = k.where;
  v.item.replaceChildren(el("span.doc-item-name", { title: cue.title }, leftOut ? `“${cue.title}” is left out:` : where), seg, edit);
  if (v.item.parentNode !== v.page) v.page.append(v.item);
  // Just above the item, at its right; a left-out item's at the top of the
  // view. Above the first item, the prelude's line makes room for it.
  const prev = entry?.previousElementSibling;
  const room = prev?.matches?.(".entry:not([data-cue])");
  if (room) prev.style.marginBottom = `${v.item.offsetHeight + 8}px`;
  // The room moves what follows it down the page.
  if ((room || roomy.length) && v.kind !== "web") paginate(v.page, v.kind);
  const top = entry ? entry.offsetTop - v.item.offsetHeight - 4 : v.scroll.scrollTop - v.page.offsetTop + 8;
  v.item.style.top = `${Math.max(0, top)}px`;
}

/** Copies the website bulletin (one piece of HTML, its styles and pictures
 *  in it) and says how to put it on the Squarespace page. */
async function copyWeb() {
  if (!app.service) return toast("Open a service first.", "warn");
  const busy = toast("Making the pictures smaller for the web…");
  const made = await call("bulletin_web");
  busy?.remove?.();
  if (!made) return;
  const { html, pictures_before: before = 0, pictures_after: after = 0, left_out: leftOut = [] } = made;
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(html);
      return true;
    } catch (e) {
      return false;
    }
  };
  const copied = await copy();
  const kb = Math.round(new Blob([html]).size / 1024);
  const size = (n) => (n >= 1024 * 1024 ? `${(n / 1024 / 1024).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`);
  // Pictures made smaller, and any that could not go in.
  const smaller = before > after * 1.1 ? el("p.muted.small", {}, `Pictures made smaller for the web: ${size(before)} → ${size(after)}.`) : null;
  const missing = leftOut.length
    ? el(
        "div.web-left-out",
        {},
        el("p", {}, `${leftOut.length === 1 ? "A picture was" : `${leftOut.length} pictures were`} left out:`),
        el("ul", {}, leftOut.map((x) => el("li", {}, x))),
      )
    : null;
  const box = el("textarea", { readonly: true }, html);
  const status = el(
    "p",
    {},
    copied
      ? `The website bulletin is copied (${kb} KB, its pictures included).`
      : `Copy the website bulletin below (${kb} KB): click in the box, select all (Ctrl/⌘ A) and copy (Ctrl/⌘ C).`,
  );
  const close = () => overlay.remove();
  const overlay = el(
    "div.modal-overlay",
    { onmousedown: (e) => e.target === overlay && close() },
    el(
      "div.modal.web-steps",
      {},
      el("h3", {}, "Website bulletin for Squarespace", helpLink("Bulletin-and-Script#the-website-bulletin-squarespace")),
      status,
      smaller,
      missing,
      el(
        "ol",
        {},
        el("li", {}, "In Squarespace, open the bulletin page and click Edit."),
        el("li", {}, "Click the page's Code Block and its pencil (or add one: + → Code)."),
        el("li", {}, "Select everything in it and paste (Ctrl/⌘ V) in place of last week's. Leave it set to HTML, with “Display source code” off."),
        el("li", {}, "Click outside the block, then Save."),
      ),
      kb > 1024 ? el("p.muted.small", {}, "Its pictures make it large: the page may load slowly on phones. Smaller pictures (the logo, music) make it lighter.") : null,
      box,
      el(
        "div.modal-actions",
        {},
        el(
          "button",
          {
            onclick: async () => {
              if (await copy()) toast("Copied again.");
              else box.select();
            },
          },
          "Copy again",
        ),
        el("button.primary", { onclick: close }, "Done"),
      ),
    ),
  );
  document.body.append(overlay);
  if (!copied) box.select();
}

async function exportDoc(kind, prayersOnly = false) {
  if (!app.service) return toast("Open a service first.", "warn");
  const path = await call("bulletin_export", { kind, prayersOnly });
  if (path) toast(`Saved ${String(path).split(/[\\/]/).pop()}; opening it in Word.`);
}

/** The download button (⤓) and its menu: the Word file or the PDF. */
function downloadMenu(kind) {
  const bulletin = kind === "bulletin";
  const item = (label, note, go) =>
    el(
      "button.download-item",
      {
        onclick: () => {
          menu.hidden = true;
          go();
        },
      },
      el("span.download-label", {}, label),
      el("span.download-note", {}, note),
    );
  // Fitted to a number of pages, or with art on them: laid out there.
  const fitted = () => bulletin && Boolean(app.service?.bulletin_fit);
  const menu = el(
    "div.settings-menu.download-menu",
    { hidden: true, role: "menu" },
    item("Word document (.docx)", bulletin ? "Book fold, to change or print in Word" : "To change or print in Word", () => (fitted() ? openPages("word") : exportDoc(kind))),
    item(
      bulletin ? "PDF for printing" : "PDF",
      bulletin ? "A booklet: two pages to each side, print on both sides and fold" : "A page to each page",
      () => (fitted() ? openPages("pdf") : exportPdf(kind)),
    ),
    bulletin
      ? item("Fit to pages…", "Choose how many pages it has, in the Word file and the PDF", () => openPages("fit"))
      : null,
    bulletin
      ? item("Print pages (trial)", "The real pages, and a PDF of them made by this app, without Word", () => openPages())
      : null,
    // The script's Prayers of the People alone, for the intercessor.
    bulletin
      ? null
      : item("Prayers of the People only (PDF)", "Just the prayers, to hand to whoever leads them", () => exportPdf(kind, true)),
    bulletin
      ? null
      : item("Prayers of the People only (.docx)", "Just the prayers, to change or print in Word", () => exportDoc(kind, true)),
  );
  const button = el(
    "button.primary.download-btn",
    {
      title: bulletin
        ? "Download the bulletin as a Word file or a PDF"
        : "Download the script, or just its Prayers of the People, as a Word file or a PDF",
      "aria-haspopup": "menu",
      onclick: (e) => {
        e.stopPropagation();
        menu.hidden = !menu.hidden;
      },
    },
    "⤓ ▾",
  );
  // Closed by a click elsewhere, or Escape.
  document.addEventListener("click", (e) => {
    if (!menu.hidden && !wrap.contains(e.target)) menu.hidden = true;
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") menu.hidden = true;
  });
  const wrap = el("div.menu-wrap", {}, button, menu);
  return wrap;
}

/** Opens "Print pages", to save its pages (`"word"`, `"pdf"`) or to choose how
 *  many there are (`"fit"`). */
function openPages(openFor = null) {
  if (!app.service) return toast("Open a service first.", "warn");
  call("print_open", { openFor });
}

/** Saves the bulletin (as a booklet) or the script as a PDF to print. */
async function exportPdf(kind, prayersOnly = false) {
  if (!app.service) return toast("Open a service first.", "warn");
  const busy = toast("Making the PDF (Word or LibreOffice is turning the bulletin into one)…");
  const path = await call("bulletin_pdf", { kind, prayersOnly });
  busy?.remove?.();
  if (!path) return;
  const name = String(path).split(/[\\/]/).pop();
  toast(kind === "bulletin" ? `Saved ${name}. Print it on both sides, flipping on the short edge, then fold.` : `Saved ${name}.`);
}

/** Service settings → Cover and back page → back page: the parish's Word file (Parish details),
 *  a Word file for this service only, or none (made from the parish
 *  details). Each choice is kept at once. */
export function backPageSetting() {
  let parishFile = null;
  const select = el("select", {
    title: "The bulletin's last page: the parish's Word file (set in Parish details), a Word file for this service only, or none (made from the parish details)",
    onchange: async () => {
      const choice = select.value;
      if (choice === "choose") {
        // Back to the choice as it was until a file is chosen.
        select.value = select.dataset.was ?? "usual";
        await call("pick_service_back_page");
      } else if (choice !== "own") {
        await call("set_service_back_page", { mode: choice });
      }
    },
  });
  const edit = el("button.small", { onclick: () => call("open_back_page"), title: "Open the back page in Word to change it; the preview shows the change once it is saved" }, "Edit in Word");
  const refresh = () => {
    const s = app.service;
    if (!s) return;
    const own = !s.no_back_page && s.back_page?.split(/[\\/]/).pop();
    const now = s.no_back_page ? "none" : own ? "own" : "usual";
    select.replaceChildren(
      el("option", { value: "usual" }, parishFile ? `The parish's: ${parishFile}` : "The parish's (from Parish details)"),
      own ? el("option", { value: "own" }, `This service's: ${own}`) : null,
      el("option", { value: "choose" }, own ? "Another Word file for this service…" : "A Word file for this service…"),
      el("option", { value: "none" }, "No Word page (made from Parish details)"),
    );
    select.value = now;
    select.dataset.was = now;
    edit.hidden = now === "none" || (!own && !parishFile);
  };
  const usual = (parish) => ((parishFile = parish?.back_page?.split(/[\\/]/).pop() ?? null), refresh());
  call("parish_get").then(usual);
  const onChange = (what) => what === "service" && refresh();
  app.on(onChange);
  refresh();
  return {
    node: el("div.back-page-row", {}, el("label.field", {}, el("span", {}, "Bulletin back page"), select), edit),
    usual, // the parish's details, changed
    dispose: () => app.listeners.delete(onChange),
  };
}

/** The parish details dialog. */
export async function openParish(pane = "main") {
  if (typeof pane !== "string") pane = "main"; // called as a click handler
  const info = (await call("parish_get")) ?? {};
  let logo = info.logo ?? null;
  let backPage = info.back_page ?? null;
  const fonts = await parishFonts(info);
  const input = (key, placeholder) => el("input", { value: info[key] ?? "", placeholder });
  const area = (key, rows, placeholder) => el("textarea", { rows, placeholder }, info[key] ?? "");
  const f = {
    name: input("name", "e.g. St. James Episcopal Church"),
    place: input("place", "e.g. Anytown, Ohio"),
    liturgy_title: input("liturgy_title", "The Holy Eucharist"),
    address: area("address", 2, "Street address"),
    phone: input("phone", ""),
    website: input("website", ""),
    email: input("email", ""),
    licence: area("licence", 2, "e.g. Music reprinted under OneLicense #A-000000. All rights reserved."),
    welcome: area("welcome", 4, "A word to visitors for the back page. Leave a blank line between paragraphs."),
    paper: el(
      "select",
      {},
      [
        ["tabloid", "11 × 17, folded (8½ × 11 pages)"],
        ["legal", "8½ × 14 (legal), folded (7 × 8½ pages)"],
        ["letter", "8½ × 11, folded (5½ × 8½ pages)"],
      ].map(([v, l]) => el("option", { value: v, selected: v === (info.paper ?? "tabloid") }, l)),
    ),
    cover_layout: el(
      "select",
      {},
      COVER_LAYOUTS.map(([v, l]) => el("option", { value: v, selected: v === (info.cover_layout ?? "above") }, l)),
    ),
    speaker_labels: el(
      "select",
      {},
      [
        ["once", "Once for each block by the same speaker"],
        ["every", "On every paragraph"],
      ].map(([v, l]) => el("option", { value: v, selected: v === (info.speaker_labels ?? "once") }, l)),
    ),
  };
  const logoImg = el("img.parish-logo");
  const showLogo = () => {
    logoImg.hidden = !logo;
    if (logo) logoImg.src = assetUrl(null, logo);
    removeBtn.hidden = !logo;
  };
  const removeBtn = el("button", { onclick: () => ((logo = null), showLogo()) }, "Remove");
  const backName = el("span.muted.small.back-file");
  const backRemove = el("button", { onclick: () => ((backPage = null), showBack()) }, "Remove");
  const showBack = () => {
    backName.textContent = backPage ? String(backPage).split(/[\\/]/).pop() : "None: made from these details";
    backRemove.hidden = !backPage;
  };
  const field = (label, node, wide) => el("label.field" + (wide ? ".wide" : ""), {}, el("span", {}, label), node);
  // The regular services.
  const services = (info.services ?? []).map((r) => ({ ...r, music: r.music ? [...r.music] : undefined }));
  const regular = regularEditor(services, () => f.paper.value);
  f.paper.addEventListener("change", () => regular.render());
  // The clergy, staff and regular preachers.
  const staff = (info.staff ?? []).map((m) => ({ ...m }));
  const staffList = el("div.staff-list");
  const renderStaff = () => {
    staffList.replaceChildren(
      el("div.staff-row.staff-head", {}, el("span", {}, "Title"), el("span", {}, "Name"), el("span", {}, "Position"), el("span", { title: "Offered as the preacher for a sermon" }, "Preaches"), el("span")),
      ...staff.map((m, i) =>
        el(
          "div.staff-row",
          {},
          el("input", { value: m.honorific ?? "", placeholder: "The Rev.", list: "parish-honorifics", oninput: (e) => (m.honorific = e.target.value) }),
          el("input", { value: m.name ?? "", placeholder: "e.g. Jane Doe", oninput: (e) => (m.name = e.target.value) }),
          el("input", { value: m.title ?? "", placeholder: "e.g. Rector, Deacon, Seminarian", oninput: (e) => (m.title = e.target.value) }),
          el("input", { type: "checkbox", checked: m.preaches !== false, title: "Offered as the preacher for a sermon", onchange: (e) => (m.preaches = e.target.checked) }),
          el("button.small.staff-remove", { title: "Remove", onclick: () => (staff.splice(i, 1), renderStaff()) }, "✕"),
        ),
      ),
      ...(staff.length ? [] : [el("p.muted.small", {}, "No one yet. Add the clergy, other staff and anyone who preaches regularly.")]),
    );
  };
  renderStaff();
  // Tabs: the parish, its bulletin, its services, the people.
  const tabs = el("div");
  const PANES = [["main", "Parish"], ["bulletin", "Bulletin"], ["services", "Services"], ["staff", "Staff & preachers"], ["prayers", "Prayer list"]];
  // The prayer list's settings (prayerlist.js).
  const prayerPane = await prayerSettingsPane(info.prayer_list);
  const overlay = el(
    "div.modal-overlay",
    { onmousedown: (e) => e.target === overlay && overlay.remove() },
    el(
      "div.modal.wide.parish-modal",
      {},
      el("h3", {}, "Parish details", helpLink("Bulletin-and-Script#parish-details")),
      tabs,
      el(
        "div.parish-grid.parish-pane.parish-main",
        {},
        field("Parish name", f.name),
        field("Place", f.place),
        field("Address", f.address, true),
        field("Phone", f.phone),
        field("Website", f.website),
        field("Email", f.email),
        el(
          "div.field",
          {},
          el("span", {}, "Logo (PNG or JPEG)"),
          el(
            "div.parish-logo-row",
            {},
            logoImg,
            el(
              "button",
              {
                onclick: async () => {
                  const p = await call("parish_pick_logo");
                  if (p) ((logo = p), showLogo());
                },
              },
              "Choose…",
            ),
            removeBtn,
          ),
        ),
      ),
      el(
        "div.parish-grid.parish-pane.parish-bulletin",
        { hidden: true },
        field("Cover title", f.liturgy_title),
        field("The logo on the bulletin cover (unless a service has its own way)", f.cover_layout),
        field("Bulletin paper (unless a service has its own)", f.paper),
        el("div.field", {}, el("span", {}, "Font of the bulletin and script (unless a service has its own)"), fonts.text),
        el("div.field", {}, el("span", {}, "Font of the headers (the title and section headings)"), fonts.heads),
        field("Speaker labels (People, All, Celebrant…) in the bulletin and script", f.speaker_labels),
        el(
          "div.field.wide",
          { title: "A page laid out in Word (announcements, a calendar, a map) printed as the bulletin's last page, in place of the welcome and contact details. A service can have its own, or none, in Service settings → Cover and back page." },
          el("span", {}, "Back page from a Word file (.docx)"),
          el(
            "div.parish-logo-row",
            {},
            backName,
            el(
              "button",
              {
                onclick: async () => {
                  const p = await call("parish_pick_back_page");
                  if (p) ((backPage = p), showBack());
                },
              },
              "Choose…",
            ),
            backRemove,
          ),
        ),
        field("Welcome for visitors", f.welcome, true),
        field("Music licence notice", f.licence, true),
      ),
      el(
        "div.parish-pane.parish-services",
        { hidden: true },
        el("p.muted.small", {}, "The parish's regular services. Schedule services makes them for the weeks ahead, each with its rite, its music and its bulletin paper; all but the day and time can still be changed when a service is made."),
        regular.node,
      ),
      el(
        "div.parish-pane.parish-staff",
        { hidden: true },
        el("p.muted.small", {}, "The clergy, staff and regular preachers. Those ticked under Preaches are offered as the preacher in a sermon's details; “Someone else” is there for a visitor."),
        el("datalist", { id: "parish-honorifics" }, HONORIFICS.map((h) => el("option", { value: h }))),
        staffList,
        el("button.small", { onclick: () => (staff.push({ honorific: "", name: "", title: "", preaches: true }), renderStaff(), staffList.querySelector(".staff-row:last-of-type input:nth-child(2)")?.focus()) }, "+ Add a person"),
      ),
      prayerPane.node,
      el(
        "div.modal-actions",
        {},
        el("button", { onclick: () => overlay.remove() }, "Cancel"),
        el(
          "button.primary",
          {
            onclick: async () => {
              const out = { logo, back_page: backPage, prayer_list: prayerPane.value(), ...fonts.value() };
              for (const [k, n] of Object.entries(f)) out[k] = n.value;
              out.services = services
                .filter((r) => /^\d{2}:\d{2}$/.test(r.time ?? ""))
                .map((r) => ({ name: (r.name ?? "").trim(), day: r.day ?? "sunday", time: r.time, rite: r.rite ?? "II", ...(r.music ? { music: r.music } : {}), ...(r.paper ? { paper: r.paper } : {}) }))
                .sort((a, b) => DAYS.indexOf(a.day) - DAYS.indexOf(b.day) || a.time.localeCompare(b.time));
              const dropped = services.length - out.services.length;
              if (dropped) toast(`${dropped} service${dropped === 1 ? "" : "s"} without a time ${dropped === 1 ? "was" : "were"} not kept.`, "warn");
              out.staff = staff
                .map((m) => ({ honorific: (m.honorific ?? "").trim(), name: (m.name ?? "").trim(), title: (m.title ?? "").trim(), preaches: m.preaches !== false }))
                .filter((m) => m.name);
              if (await call("parish_set", { info: out })) {
                overlay.remove();
                toast("Parish details saved");
              }
            },
          },
          "Save",
        ),
      ),
    ),
  );
  showLogo();
  showBack();
  document.body.append(overlay);
  tabs.replaceWith(tabbed(PANES.map(([key, label]) => [key, label, overlay.querySelector(`.parish-${key}`)]), pane).bar);
  if (pane === "main") f.name.focus();
}

export function initBulletin() {
  const vs = ["bulletin", "script", "web"].map(makeView).filter(Boolean);
  if (!vs.length) return;
  const later = debounce(() => vs.forEach(refresh), 250);
  app.on((what) => {
    if (what === "service") later();
    if (what === "selection") {
      vs.forEach((v) => markSelected(v, true));
      renderItem();
    }
  });
  listen("episco://parish", later);
  // Showing a tab brings it up to date.
  for (const v of vs) {
    document.querySelector(`.tabs button[data-tab="${v.kind}"]`)?.addEventListener("click", () => {
      if (v.stale) refresh(v);
      // Measured only while showing: once the tab is drawn.
      else requestAnimationFrame(() => v.repage());
    });
  }
  // Back from changing the back page in Word: show the change.
  window.addEventListener("focus", () => {
    const v = views.bulletin;
    if (v && visible(v) && v.page.querySelector(".back.from-word")) refresh(v);
  });
  // The page's own font, once loaded, sets where the pages break.
  document.fonts?.ready.then(() => vs.forEach((v) => v.repage()));
}
