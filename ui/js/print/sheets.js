// The bulletin laid out on real pages: its pieces moved onto sheets of the
// paper's size, one after another, each page filled before the next starts.
// What is on the screen is what is printed: the PDF is made of these sheets
// (src-tauri/src/print.rs).
//
// Pages are filled as Word fills them: an item's line and a section's heading
// keep with what follows them; a paragraph that does not fit is split between
// lines, at least two on each page; anything else starts the next page.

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
export const blanksFor = (pages) => Math.ceil(pages / 4) * 4 - pages;

/** The pieces the pages are filled with, in order; `path`: the elements
 *  (an item, the back page) each is in. */
function pieces(doc) {
  const out = [];
  const add = (n, path) => {
    if (n.matches("hr.page-break")) return out.push({ newPage: true });
    if (n.matches("footer.back")) out.push({ newPage: true });
    if (n.matches("section.entry, footer.back, .back .contact")) {
      return [...n.children].forEach((c) => add(c, [...path, n]));
    }
    out.push({
      el: n,
      path,
      keep: n.matches("p.line, h2"),
      split: n.matches(".rubric, .speech, .verse, .prose, .back > p"),
    });
  };
  [...doc.children].forEach((n) => add(n, []));
  return out;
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

/** Splits a paragraph at the last line above `foot`. Returns what is left
 *  of it, for the next page, or null if it should go over whole. */
function split(el, foot) {
  const box = el.querySelector(":scope > .said") ?? el;
  const lines = linesOf(box);
  const here = Math.min(lines.filter((l) => l.foot <= foot + 0.5).length, lines.length - 2);
  if (here < 2) return null;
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

/** Lays `doc` (the bulletin's article, its pictures loaded) out on sheets in
 *  `host`. Returns the sheets, their size, and those with more than fits. */
export function layOut(doc, host) {
  const size = pageSize(doc);
  const room = size.height - 2 * MARGIN;
  const sheets = [];
  const tooLong = [];
  let article = null;
  let placed = [];
  const from = new WeakMap(); // an item's part on a page → the item
  const newSheet = () => {
    const sheet = document.createElement("div");
    sheet.className = "sheet";
    sheet.style.width = `${size.width}px`;
    sheet.style.height = `${size.height}px`;
    article = doc.cloneNode(false);
    sheet.append(article);
    host.append(sheet);
    sheets.push(sheet);
    placed = [];
  };
  const place = (p) => {
    let into = article;
    for (const outer of p.path) {
      let part = into.lastElementChild;
      if (!part || from.get(part) !== outer) {
        part = outer.cloneNode(false);
        from.set(part, outer);
        into.append(part);
      }
      into = part;
    }
    into.append(p.el);
    placed.push(p);
  };
  const takeBack = () => {
    const p = placed.pop();
    let outer = p.el.parentElement;
    p.el.remove();
    while (outer !== article && !outer.childElementCount) {
      const up = outer.parentElement;
      outer.remove();
      outer = up;
    }
    return p;
  };

  const queue = pieces(doc);
  newSheet();
  while (queue.length) {
    const p = queue.shift();
    if (p.newPage) {
      if (placed.length) newSheet();
      continue;
    }
    place(p);
    if (p.el.matches(".cover")) {
      fitCoverPicture(article);
      fitCoverCaption(article);
    }
    if (p.el.querySelector?.(".bk-cols") || p.el.matches(".bk-cols")) layoutColumns(article, room);
    const foot = article.getBoundingClientRect().top + room;
    if (p.el.getBoundingClientRect().bottom <= foot + 0.5) continue;
    // Only empty lines left (as Word has after a table): no page for them.
    if ([p, ...queue].every(isBlank)) {
      takeBack();
      break;
    }
    if (p.split) {
      const rest = split(p.el, foot);
      if (rest) {
        newSheet();
        queue.unshift({ ...p, el: rest });
        continue;
      }
    }
    if (placed.length === 1) {
      // Longer than a page by itself: what is over is cut off.
      tooLong.push(sheets.length);
      if (queue.length && !queue.every(isBlank)) newSheet();
      continue;
    }
    // Over to the next page, with the lines that keep with it (unless
    // they are the whole of this one).
    let n = 1;
    while (n < placed.length && placed.at(-1 - n).keep) n++;
    if (n === placed.length) n = 1;
    const over = [];
    while (n--) over.unshift(takeBack());
    queue.unshift(...over);
    newSheet();
  }
  if (sheets.length > 1 && !placed.length) sheets.pop().remove();
  sheets.at(-1).classList.add("last");
  return { sheets, size, tooLong };
}
