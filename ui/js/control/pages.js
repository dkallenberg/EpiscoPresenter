// Where the pages of the printed bulletin and the script break, shown in
// their previews: a line across the page at each break, numbered, with the
// rest of a page left blank where Word would carry what follows over.
//
// The Word file (crates/episco-core/src/docx.rs) has pages of a fixed size,
// its margins 0.5 in (the script's 0.75 in). Here the page's height within
// its margins is filled as Word fills it: an item's line and a section's
// heading keep with what follows them; a paragraph that will not fit is
// split between lines, leaving at least two on each page; anything else
// starts the next page. A new page the file asks for (after a title page,
// before the Great Thanksgiving, the back page) starts one here too. It is
// close to Word's, not exact: the fonts and spacing differ a little.

const IN = 96; // CSS pixels to the inch

/** The height of a page within its margins, in inches (docx.rs Page). */
function pageInches(kind, doc) {
  if (kind === "script") return 11 - 2 * 0.75;
  // Each half of the folded sheet: 11 × 17 → 8½ × 11, legal and letter → … × 8½.
  return doc.classList.contains("paper-tabloid") ? 11 - 1 : 8.5 - 1;
}

/** The pieces the page is filled with, in order. */
function units(doc) {
  const out = [];
  const add = (n) => {
    if (n.matches(".page-fill, .page-mark, .doc-item-bar")) return;
    if (getComputedStyle(n).display === "none") return;
    if (n.matches("hr.page-break")) return out.push({ el: n, force: true });
    if (n.matches("section.entry, .back .contact")) return [...n.children].forEach(add);
    if (n.matches("footer.back")) {
      // The back page is a page of its own.
      out.push({ el: n, force: true, before: true });
      return [...n.children].forEach(add);
    }
    out.push({
      el: n,
      // Word's "keep with next": an item's line, a heading.
      keep: n.matches("p.line, h2"),
      // Paragraphs of text, which Word splits between pages.
      split: n.matches(".rubric, .speech, .verse, .prose, .missing, .back > p"),
    });
  };
  [...doc.children].forEach(add);
  return out;
}

/** A back page's columns from Word (backpage.rs), laid out as Word lays
 *  them: each its own width; filled in turn to the foot of the page, or
 *  balanced when another section follows. `room` is the page's height. */
export function layoutColumns(doc, room) {
  const back = doc.querySelector("footer.back.from-word");
  if (!back) return;
  for (const box of back.querySelectorAll(".bk-cols[data-cols]")) {
    // Undone first: the blocks back in one column, to measure.
    const blocks = [...box.querySelectorAll(":scope > .bk-col > *"), ...box.querySelectorAll(":scope > :not(.bk-col)")];
    box.replaceChildren(...blocks);
    box.style.columnCount = "";
    box.style.display = "flex";
    box.style.alignItems = "flex-start";
    const n = Number(box.dataset.cols) || 2;
    const twip = 1 / 15; // CSS pixels to the twip
    const given = (box.dataset.widths ?? "").split(" ").filter(Boolean).map((x) => x.split(":").map(Number));
    const space = (Number(box.dataset.space) || 720) * twip;
    const width = box.clientWidth;
    const cols = [];
    for (let i = 0; i < n; i++) {
      const [w, gap] = given[i] ?? [];
      const col = document.createElement("div");
      col.className = "bk-col";
      col.style.flex = "none";
      col.style.width = `${w ? w * twip : (width - space * (n - 1)) / n}px`;
      if (i < n - 1) col.style.marginRight = `${gap ? gap * twip : space}px`;
      cols.push(col);
    }
    box.replaceChildren(...cols);
    // Word fills a page's last section's columns in turn, to the foot of
    // the page (the back page starts a page); else it balances them.
    const top = box.getBoundingClientRect().top - back.getBoundingClientRect().top;
    const left = Math.max(0, room - (top % room));
    let height = left;
    if (box.dataset.fill === "balance") {
      cols[0].append(...blocks);
      height = Math.min(left, cols[0].getBoundingClientRect().height / n + 1);
      cols[0].replaceChildren();
    }
    let i = 0;
    for (const b of blocks) {
      cols[i].append(b);
      if (i < n - 1 && cols[i].getBoundingClientRect().height > height + 0.5 && cols[i].children.length > 1) {
        b.remove();
        i += 1;
        cols[i].append(b);
      }
    }
  }
}

/** Takes away the marks and blank space of the last time. */
export function clearPages(page) {
  for (const n of page.querySelectorAll(".page-fill, .page-mark")) n.remove();
  for (const n of page.querySelectorAll("hr.page-break")) n.style.height = "";
}

/** Marks where the pages break in `page` (a .doc-page holding the
 *  bulletin's or script's article), for `kind` "bulletin" or "script". */
export function paginate(page, kind) {
  clearPages(page);
  const doc = page.querySelector("article.doc");
  // Not drawn (its tab not showing): nothing to measure.
  if (!doc || !page.offsetParent) return;
  const H = pageInches(kind, doc) * IN;
  layoutColumns(doc, H);
  const origin = () => page.getBoundingClientRect().top;
  const box = (n) => {
    const r = n.getBoundingClientRect();
    const o = origin();
    return { top: r.top - o, bottom: r.bottom - o };
  };
  const pad = parseFloat(getComputedStyle(page).paddingTop) || 0;
  let start = pad; // the top of this page's text
  let pages = 1;
  const marks = [];
  const mark = (y, forced) => {
    pages += 1;
    marks.push({ y, n: pages, forced });
    start = y;
  };
  // Blank space before `n` to the foot of this page, and a new page.
  const fillBefore = (n, forced) => {
    const fill = document.createElement("div");
    fill.className = "page-fill";
    n.before(fill);
    const top = box(fill).top;
    fill.style.height = `${Math.max(0, start + H - top)}px`;
    mark(Math.max(top, start + H), forced);
  };

  const list = units(doc);
  let first = 0; // the first piece on this page
  for (let i = 0; i < list.length; i++) {
    const u = list[i];
    if (u.force) {
      const top = box(u.el).top;
      // Nothing on this page yet (as after a title page, which fills one).
      if (i === first || top <= start + 1) {
        first = i + 1;
        continue;
      }
      if (u.before) fillBefore(u.el, true);
      else {
        u.el.style.height = `${Math.max(0, start + H - top)}px`;
        mark(Math.max(top, start + H), true);
      }
      first = i + 1;
      continue;
    }
    const { top, bottom } = box(u.el);
    if (bottom <= start + H + 0.5) continue;
    // Too long for what is left of the page.
    if (u.split) {
      const cs = getComputedStyle(u.el.querySelector(".said") ?? u.el);
      const lh = parseFloat(cs.lineHeight) || parseFloat(cs.fontSize) * 1.25;
      const lines = Math.round((bottom - top) / lh);
      const room = Math.floor((start + H - top) / lh);
      // Two lines at least on each page, else the whole of it goes over.
      const here = Math.min(room, lines - 2);
      if (here >= 2) {
        mark(top + here * lh, false);
        first = i;
        i--; // what is left of it may be longer than a page too
        continue;
      }
    }
    // Carry it over, with the lines that keep with it.
    let from = i;
    while (from > first && list[from - 1].keep) from--;
    // Not the whole page: then only this piece goes over.
    if (from === first) from = i;
    if (from === first) {
      // Longer than a page by itself: it runs over the foot of each page.
      while (bottom > start + H + 0.5) mark(start + H, false);
      first = i + 1;
      continue;
    }
    fillBefore(list[from].el, false);
    first = from;
    i = from - 1;
  }

  // The last page, to its foot.
  const end = document.createElement("div");
  end.className = "page-fill";
  doc.append(end);
  end.style.height = `${Math.max(0, start + H - box(end).top)}px`;

  for (const m of marks) {
    page.append(
      el("div", `page-mark${m.forced ? " forced" : ""}`, m.y, `Page ${m.n}`, m.forced ? "A new page starts here" : "The page breaks here"),
    );
  }
  // How many pages, and for the bulletin, the sheets they are printed on.
  let total = `${pages} page${pages === 1 ? "" : "s"}`;
  if (kind === "bulletin") {
    const sheets = Math.ceil(pages / 4);
    const blank = sheets * 4 - pages;
    total += ` · ${sheets} sheet${sheets === 1 ? "" : "s"}, folded`;
    if (blank) total += ` · ${blank} blank page${blank === 1 ? "" : "s"}`;
  }
  page.append(el("div", "page-mark end", start + H, `End of page ${pages} · ${total}`, "The end of the last page"));
  return pages;
}

function el(tag, cls, y, label, title) {
  const n = document.createElement(tag);
  n.className = cls;
  n.style.top = `${y}px`;
  n.title = title;
  const s = document.createElement("span");
  s.textContent = label;
  n.append(s);
  return n;
}
