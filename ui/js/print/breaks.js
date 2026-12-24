// Where the pages of the bulletin break: chosen for the whole of it at once,
// so that no item leaves a line or two alone at the foot or head of a page.
// Only numbers here; sheets.js measures the page and moves the pieces.

/** What an ill-placed break costs; the least in all is chosen. */
const COST = {
  within: 30, // in an item, not between two
  stanza: 12, // … between two stanzas of a hymn or verses of a psalm
  music: 5, // … between two lines of music: better than a large gap
  few: 80, // fewer than FEW lines of an item left behind or carried over
  short: 80, // in an item short enough to be kept whole
  answer: 60, // between a versicle and the people's answer
  rubric: 60, // between a rubric and what it introduces
  paragraph: 25, // in the middle of a paragraph
  blank: 40, // a page all but empty (less for less)
  tooLong: 5000, // more than a page holds
};
const FEW = 4;

/** Every place a page could end, from the measured `pieces` (each
 *  `{ top, bottom, item, keep, rubric, answer, stanza, music, whole, lines }`;
 *  `lines`: the foot of each line of a paragraph and the top of the next) and `items`
 *  (`{ top, bottom }`). `line`: a line's height; `room`: a page's. */
export function places(pieces, items, line, room) {
  const out = [];
  const inItem = (p, foot, head) => {
    const it = items[p.item];
    if (!it) return 0;
    let cost = 0;
    if (it.bottom - it.top <= room / 3) cost += COST.short;
    if (foot - it.top < (FEW - 0.5) * line) cost += COST.few;
    if (it.bottom - head < (FEW - 0.5) * line) cost += COST.few;
    return cost;
  };
  pieces.forEach((p, i) => {
    const before = pieces[i - 1];
    if (!before) out.push({ piece: 0, line: 0, foot: p.top, head: p.top, cost: 0 });
    else if (!before.keep) {
      let cost = 0;
      if (p.item != null && p.item === before.item) {
        cost = (p.music && before.music ? COST.music : p.stanza && before.stanza ? COST.stanza : COST.within) + inItem(p, before.bottom, p.top);
        if (p.answer) cost += COST.answer;
        if (before.rubric) cost += COST.rubric;
      }
      out.push({ piece: i, line: 0, foot: before.bottom, head: p.top, cost });
    }
    // Between a paragraph's lines, two at least on each side; a stanza or a
    // few lines only if a page can't hold them.
    const n = (p.lines?.length ?? 0) + 1;
    if (n < 4 || (p.whole && p.bottom - p.top <= room)) return;
    for (let k = 2; k <= n - 2; k++) {
      const { foot, head } = p.lines[k - 1];
      out.push({ piece: i, line: k, foot, head, cost: COST.within + COST.paragraph + inItem(p, foot, head) + (n < 7 ? 20 : 0) });
    }
  });
  const last = pieces.at(-1);
  out.push({ piece: pieces.length, line: 0, foot: last.bottom, head: last.bottom, cost: 0 });
  return out;
}

/** The best breaks for each number of pages, up to `most` more than the
 *  fewest: a list of `{ pages, cost, breaks }`, fewest pages first. */
export function choose(at, room, most = 3) {
  const end = at.length - 1;
  // best[b][k]: the least cost of k pages ending at place b, and the place
  // the last of them starts at.
  const best = at.map(() => new Map());
  best[0].set(0, { cost: 0, from: -1 });
  let shortest = at.map(() => Infinity);
  shortest[0] = 0;
  for (let b = 1; b <= end; b++) {
    for (let a = b - 1; a >= 0; a--) {
      const height = at[b].foot - at[a].head;
      const over = height > room + 0.5;
      // Longer than a page: only as the one thing on it.
      if (over && a !== b - 1) break;
      const left = Math.max(0, room - height) / room;
      const cost = at[b].cost + (over ? COST.tooLong : b === end ? 0 : COST.blank * left * left);
      for (const [k, v] of best[a]) {
        const now = best[b].get(k + 1);
        if (!now || v.cost + cost < now.cost) best[b].set(k + 1, { cost: v.cost + cost, from: a });
        shortest[b] = Math.min(shortest[b], k + 1);
      }
    }
    for (const k of best[b].keys()) if (k > shortest[b] + most) best[b].delete(k);
  }
  return [...best[end].entries()]
    .sort((x, y) => x[0] - y[0])
    .map(([pages, { cost }]) => {
      const breaks = [];
      for (let b = end, k = pages; k > 0; k--) {
        b = best[b].get(k).from;
        if (k > 1) breaks.unshift(at[b]);
      }
      return { pages, cost, breaks };
    });
}

/** Parts that each start a new page, put together: the best way to lay them
 *  all out for each whole number of pages. */
export function together(parts) {
  let all = [{ pages: 0, cost: 0, ways: [] }];
  for (const part of parts) {
    const next = new Map();
    for (const a of all) {
      for (const w of part) {
        const pages = a.pages + w.pages;
        const cost = a.cost + w.cost;
        if (!next.has(pages) || cost < next.get(pages).cost) next.set(pages, { pages, cost, ways: [...a.ways, w] });
      }
    }
    all = [...next.values()];
  }
  return all.sort((x, y) => x.pages - y.pages);
}

/** The pages of the folded sheets that hold `pages`. */
export const folded = (pages) => Math.ceil(pages / 4) * 4;

/** How much better the breaks must be to tighten for them alone. */
const BETTER = 40;

/** The best of `tries` (one for each step of tightening, `{ step, ways }`,
 *  the loosest first) on `few` to `most` pages: the loosest that fits, or a
 *  tighter one only where the pages break much better. */
function best(tries, price, most, few = 0) {
  let found = null;
  for (const t of tries) {
    let own = null;
    for (const way of t.ways) {
      const cost = way.cost + price(t.step);
      if (way.pages <= most && way.pages >= few && (!own || cost < own.cost)) own = { step: t.step, way, cost };
    }
    if (own && (!found || own.cost < found.cost - BETTER)) found = own;
  }
  return found;
}

/** What `fit` (`{ pages, art }`: the pages to condense to, none for as it
 *  falls, and how many pictures there are for blank pages) comes to:
 *  `{ step, way, pages, art, spare, missed }`: the folded pages, the pictures
 *  there is room for, the pages the text leaves for them, and whether it
 *  can't be condensed so far (then as far as it can be). */
export function plan(tries, price, { pages = null, art = 0 } = {}) {
  const loose = folded(tries[0].ways[0].pages);
  const least = folded(Math.min(...tries.map((t) => t.ways[0].pages)));
  const missed = Boolean(pages) && least > pages;
  const most = pages ? Math.min(loose, Math.max(pages, least)) : loose;
  // Nothing is tightened unless it was asked for: to save a sheet, or, for as
  // many pages as there are anyway, to break them better.
  const from = pages && pages <= loose ? tries : tries.slice(0, 1);
  // Tightened on the same sheets, it fills as many pages as it did: fewer
  // would only leave more of them blank.
  const few = most === loose && from.length > 1 ? best(tries.slice(0, 1), price, most).way.pages : 0;
  let made = best(from, price, most, few);
  const spare = most - tries.find((t) => t.step === made.step).ways[0].pages;
  const shown = Math.min(art, spare);
  if (shown) made = best(from, price, most - shown, Math.min(few, most - shown));
  return { step: made.step, way: made.way, pages: most, art: shown, spare, missed };
}

/** The choices there are: as it falls; the same pages, tightened, where they
 *  break much better so; then each number of pages it can be
 *  condensed to, each `{ to, ...plan }`; `tooFew`: the next number down, which
 *  it can't be, and `least`, the pages it needs at the smallest. `suggested`:
 *  the choice for the pages left blank: three are condensed away and one
 *  takes a picture; two may go either way (none suggested). */
export function choices(tries, price) {
  const asIs = { to: null, ...plan(tries, price) };
  const cost = (c) => c.way.cost + price(c.step);
  const same = { to: asIs.pages, ...plan(tries, price, { pages: asIs.pages }) };
  const list = cost(same) < cost(asIs) - BETTER ? [asIs, same] : [asIs];
  const least = Math.min(...tries.map((t) => t.ways[0].pages));
  let to = asIs.pages - 4;
  for (; to >= least; to -= 4) list.push({ to, ...plan(tries, price, { pages: to }) });
  const fewer = list.find((c) => c.pages < asIs.pages);
  const suggested = asIs.spare === 2 && fewer ? null : asIs.spare === 3 && fewer ? fewer : asIs;
  return { list, tooFew: to > 0 ? to : null, least, suggested };
}
