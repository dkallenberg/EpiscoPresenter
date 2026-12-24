// The bulletin laid out on real pages: its pieces moved onto sheets of the
// paper's size, one after another, each page filled before the next starts.
// What is on the screen is what is printed: the PDF is made of these sheets
// (src-tauri/src/print.rs).
//
// First everything is measured on one long page; breaks.js chooses where the
// pages end, and tighten.js makes it take less room where that saves paper.

import { choose, folded, places, together } from "/js/print/breaks.js";
import { stepsFor, take } from "/js/print/tighten.js";
import { layoutColumns } from "/js/control/pages.js";
import { fitCoverCaption, fitCoverPicture } from "/js/cover.js";

const IN = 96; // CSS pixels to the inch
const MARGIN = 0.5 * IN;

/** A page's size in CSS pixels: half the sheet, folded (docx.rs Page). */
export function pageSize(doc) {
  if (doc.classList.contains("paper-tabloid")) return { width: 8.5 * IN, height: 11 * IN };
  if (doc.classList.contains("paper-legal")) return { width: 7 * IN, height: 8.5 * IN };
  return { width: 5.5 * IN, height: 8.5 * IN };
}

/** How many blank pages make `pages` a whole number of folded sheets. */
export const blanksFor = (pages) => folded(pages) - pages;

/** The bulletin's parts, each starting a new page, as the pieces its pages are
 *  filled with, in order; `path`: the elements (an item, the back page) each
 *  is in. */
function partsOf(doc) {
  const parts = [[]];
  const add = (n, path) => {
    if (n.matches("hr.page-break")) return parts.push([]);
    if (n.matches("footer.back")) parts.push([]);
    if (n.matches("section.entry, footer.back, .back .contact")) {
      return [...n.children].forEach((c) => add(c, [...path, n]));
    }
    parts.at(-1).push({
      el: n,
      path,
      keep: n.matches("p.line, h2"),
      split: n.matches(".rubric, .speech, .verse, .prose, .back > p"),
    });
  };
  [...doc.children].forEach((n) => add(n, []));
  // Empty lines at the end of a part (as Word has after a table): no page for them.
  for (const p of parts) while (p.length && isBlank(p.at(-1))) p.pop();
  return parts.filter((p) => p.length);
}

/** Whether a piece prints nothing: an empty line. */
const isBlank = (p) => Boolean(p.el) && !p.el.textContent.replace(/[\s\u200b]/g, "") && !p.el.matches("img") && !p.el.querySelector("img");

/** The lines `box`'s text is drawn in: where each starts, and its foot. */
function linesOf(box) {
  const lines = [];
  const height = parseFloat(getComputedStyle(box).lineHeight) || 0;
  const walker = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
  const range = document.createRange();
  let last = null;
  for (let t; (t = walker.nextNode()); last = t) {
    if (t.parentElement.closest(".tail")) continue; // beside the last line
    for (let i = 0; i < t.length; i++) {
      if (/\s/.test(t.data[i])) continue;
      // A line starts only after a space or a dash (looked at no closer: a
      // long bulletin has many letters).
      if (i && !/[\s\u200b/\u2010-\u2014-]/.test(t.data[i - 1])) continue;
      range.setStart(t, i);
      range.setEnd(t, i + 1);
      const r = range.getBoundingClientRect();
      if (!r.height) continue;
      const line = lines.at(-1);
      // Another line: below the middle of this one.
      if (!line || r.top > line.top + line.height / 2) {
        const foot = r.bottom + Math.max(0, (height - r.height) / 2);
        lines.push({ node: t, offset: i, before: i ? t : last, top: r.top, height: r.height, foot });
      } else {
        line.foot = Math.max(line.foot, r.bottom + Math.max(0, (height - r.height) / 2));
      }
    }
  }
  return lines;
}

/** The box a piece's words are in, beside its speaker or number. */
const wordsOf = (el) => el.querySelector(":scope > .said") ?? el;

/** Splits a paragraph after its first `here` lines. Returns what is left of
 *  it, for the next page. */
function split(el, here) {
  const box = wordsOf(el);
  const lines = linesOf(box);
  const at = lines[here];
  const ln = at.node.parentElement.closest(".ln");
  // In the middle of a line of verse or prose, not at one of its own breaks.
  const within = !ln || (at.before && ln.contains(at.before) && ln === lines[here - 1].node.parentElement.closest(".ln"));
  const range = document.createRange();
  range.setStart(at.node, at.offset);
  range.setEnd(box, box.childNodes.length);
  const broken = brokenBefore(box, at);
  const left = range.extractContents();
  const rest = el.cloneNode(false);
  let into = rest;
  if (box !== el) {
    // The speaker or the verse's number is not said again; its column stays.
    for (const c of el.children) {
      const copy = c.cloneNode(false);
      rest.append(copy);
      if (c === box) into = copy;
    }
  }
  into.append(left);
  if (within) (into.querySelector(".ln") ?? into).classList.add("carried");
  rest.style.marginTop = "0";
  // The last line here is not the paragraph's last: as wide as the others.
  if (!broken && getComputedStyle(box).textAlign === "justify") box.style.textAlignLast = "justify";
  return rest;
}

/** Whether the line starting at `at` follows a line break of the text's own. */
function brokenBefore(box, at) {
  const r = document.createRange();
  r.setStart(box, 0);
  r.setEnd(at.node, at.offset);
  const br = [...r.cloneContents().querySelectorAll("br")].at(-1);
  if (!br) return false;
  let after = "";
  for (let n = br; n; n = n.parentNode) for (let s = n.nextSibling; s; s = s.nextSibling) after += s.textContent;
  return !after.trim();
}

/** Lays `doc` out on one long page in `host` and measures it. */
function measure(doc, host, size) {
  const long = document.createElement("div");
  long.className = "sheet measuring";
  long.style.width = `${size.width}px`;
  long.append(doc);
  host.append(long);
  if (doc.querySelector(".cover")) {
    fitCoverPicture(doc);
    fitCoverCaption(doc);
  }
  return long;
}

/** The ways to lay out `doc`, as it stands, for each number of pages. */
function waysFor(doc, room) {
  const first = doc.querySelector(".entry") ?? doc;
  const line = parseFloat(getComputedStyle(first).lineHeight) || 20;
  if (doc.querySelector(".bk-cols")) layoutColumns(doc, room);
  return together(
    partsOf(doc).map((part) => {
      const itemOf = new Map();
      const items = [];
      const pieces = part.map((p) => {
        const r = p.el.getBoundingClientRect();
        const outer = p.path[0];
        if (outer && !itemOf.has(outer)) {
          itemOf.set(outer, items.length);
          items.push({ top: r.top, bottom: r.bottom });
        }
        const item = outer ? itemOf.get(outer) : null;
        if (item != null) items[item].bottom = Math.max(items[item].bottom, r.bottom);
        const stanza = p.el.matches(".verse");
        let lines = null;
        if (p.split && r.height > 3.5 * line) {
          const all = linesOf(wordsOf(p.el));
          lines = all.slice(1).map((l, i) => ({ foot: all[i].foot, head: l.top - Math.max(0, line - l.height) / 2 }));
        }
        return {
          top: r.top,
          bottom: r.bottom,
          item,
          keep: p.keep,
          rubric: p.el.matches(".rubric"),
          stanza,
          music: p.el.matches(".music"),
          whole: stanza || (p.el.matches(".speech") && r.height < 6.5 * line),
          answer: p.el.matches(".speech") && /^(People|All|Response)$/i.test(p.el.querySelector(".who")?.textContent.trim() ?? "") && r.height < 2.5 * line,
          lines,
        };
      });
      return choose(places(pieces, items, line, room), room);
    }),
  );
}

/** Measures the bulletin at each step of tightening it (tighten.js), but for
 *  those in `without`. `make` gives it anew each time, its pictures loaded.
 *  Returns `{ size, steps, tries, price }`, for breaks.js. */
export async function survey(make, host, without) {
  const steps = stepsFor(without);
  const doc = await make();
  const size = pageSize(doc);
  const long = measure(doc, host, size);
  const tries = steps.map((s, step) => {
    take(doc, s);
    return { step, ways: waysFor(doc, size.height - 2 * MARGIN) };
  });
  long.remove();
  return { size, steps, tries, price: (n) => steps[n].price };
}

/** The layout for the Word file (docx.rs `Fitted`), but for the pages left
 *  over: the pieces that start a page, the lines joined, and the spaces. */
function fittedOf(doc, parts, way) {
  const at = (el) => el.dataset.at?.split(".").map(Number);
  const number = (name, usual) => parseFloat(doc.style.getPropertyValue(name)) || usual;
  const starts = parts.flatMap((part, i) => way.ways[i].breaks.filter((b) => !b.line).map((b) => at(part[b.piece].el))).filter(Boolean);
  return {
    breaks: starts.filter((s) => s.length === 2),
    music_breaks: starts.filter((s) => s.length === 3),
    joined: [...doc.querySelectorAll("[data-joined][data-at]")].map((el) => ({
      at: at(el),
      lines: el.dataset.joined === "all" ? null : el.dataset.joined.split(",").map(Number),
      between: el.dataset.between,
    })),
    text: number("--text", 12),
    lead: number("--lead", 1.25),
    gap: number("--gap", 1),
    music: number("--music", 100) / 100,
  };
}

/** Lays the bulletin out on sheets in `host`, as was planned: `step` of
 *  `steps`, and its `way`. Returns the sheets and those with more than fits. */
export async function layOut(make, host, { size, steps }, { step, way: planned }) {
  const doc = await make();
  const room = size.height - 2 * MARGIN;
  const long = measure(doc, host, size);
  // Each piece's place in the service, as the Word file numbers them.
  // (A picture of music is one piece, whatever lines it is drawn in.)
  [...doc.querySelectorAll(".entry")].forEach((e, i) => {
    let j = -1;
    for (const c of e.children) {
      const line = Number(c.dataset.part ?? 0);
      if (!line) j++;
      c.dataset.at = line ? `${i}.${j}.${line}` : `${i}.${j}`;
    }
  });
  for (const s of steps.slice(0, step + 1)) take(doc, s);
  const way = waysFor(doc, room).find((w) => w.pages === planned.pages) ?? planned;
  const parts = partsOf(doc);
  const fitted = fittedOf(doc, parts, way);
  const sheets = [];
  let article = null;
  const from = new WeakMap(); // an item's part on a page → the item
  const newSheet = () => {
    const sheet = document.createElement("div");
    sheet.className = "sheet";
    sheet.style.width = `${size.width}px`;
    sheet.style.height = `${size.height}px`;
    article = doc.cloneNode(false);
    sheet.append(article);
    long.before(sheet);
    sheets.push(sheet);
  };
  const place = (el, path) => {
    let into = article;
    for (const outer of path) {
      let part = into.lastElementChild;
      if (!part || from.get(part) !== outer) {
        part = outer.cloneNode(false);
        from.set(part, outer);
        into.append(part);
      }
      into = part;
    }
    into.append(el);
  };
  parts.forEach((part, i) => {
    newSheet();
    const breaks = [...way.ways[i].breaks];
    part.forEach((p, n) => {
      let el = p.el;
      let done = 0; // its lines on the pages before
      if (breaks[0]?.piece === n && !breaks[0].line) {
        breaks.shift();
        newSheet();
      }
      place(el, p.path);
      while (breaks[0]?.piece === n) {
        const { line } = breaks.shift();
        el = split(el, line - done);
        done = line;
        newSheet();
        place(el, p.path);
      }
    });
  });
  long.remove();
  const tooLong = [];
  sheets.forEach((s, i) => {
    const foot = s.getBoundingClientRect().top + MARGIN + room;
    const last = s.querySelector(".doc").getBoundingClientRect();
    // (A little over is only the space after the last line.)
    if (last.bottom > foot + 12) tooLong.push(i + 1);
  });
  return { sheets, tooLong, fitted };
}
