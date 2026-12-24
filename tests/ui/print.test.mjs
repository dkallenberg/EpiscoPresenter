// The bulletin's real pages (ui/js/print): sizes and folding.
import assert from "node:assert/strict";
import { test } from "node:test";
import "./setup.mjs";

const { blanksFor, pageSize } = await import("/js/print/sheets.js");

test("pages are made up to whole folded sheets", () => {
  assert.deepEqual([1, 4, 5, 20, 21].map(blanksFor), [3, 0, 3, 0, 3]);
});

test("a page is half the sheet, in whole CSS pixels", () => {
  const size = (paper) => pageSize({ classList: { contains: (c) => c === `paper-${paper}` } });
  assert.deepEqual(size("legal"), { width: 672, height: 816 });
  assert.deepEqual(size("tabloid"), { width: 816, height: 1056 });
  assert.deepEqual(size("letter"), { width: 528, height: 816 });
});

const { choices, choose, places, plan, together } = await import("/js/print/breaks.js");

const { pairing, saysOf, stepsFor } = await import("/js/print/tighten.js");

/** Items of lines 20 high, a title kept with the first, one under another. */
function stack(counts) {
  const pieces = [];
  const items = [];
  let y = 0;
  counts.forEach((n, item) => {
    items.push({ top: y, bottom: y + n * 20 });
    for (let i = 0; i < n; i++, y += 20) pieces.push({ top: y, bottom: y + 20, item, keep: i === 0 && n > 1 });
  });
  return { pieces, items };
}
const breaksOf = (counts, room, pages) => {
  const { pieces, items } = stack(counts);
  const ways = choose(places(pieces, items, 20, room), room);
  return (pages ? ways.find((w) => w.pages === pages) : ways[0]).breaks.map((b) => b.piece);
};

test("an item that would leave a line or two behind goes over whole", () => {
  // Pages of 20 lines: 17, then an item of 6.
  assert.deepEqual(breaksOf([17, 6], 400), [17]);
  // A long one is divided, with four lines at least on each side.
  assert.deepEqual(breaksOf([10, 21], 400), [20]);
  // One that would leave only two lines for the next page: over whole.
  assert.deepEqual(breaksOf([4, 18], 400), [4]);
});

test("a title is never left at the foot of a page", () => {
  assert.ok(!breaksOf([19, 30], 400).includes(20));
});

test("music goes on over a page rather than leave half of one blank", () => {
  // Pages of 20 lines: 10 of text, then a title and four lines of music,
  // each four lines tall.
  const pieces = [{ top: 0, bottom: 200, item: 0 }, { top: 200, bottom: 220, item: 1, keep: true }];
  for (let y = 220; y < 540; y += 80) pieces.push({ top: y, bottom: y + 80, item: 1, music: true });
  const items = [{ top: 0, bottom: 200 }, { top: 200, bottom: 540 }];
  assert.deepEqual(choose(places(pieces, items, 20, 400), 400)[0].breaks.map((b) => b.piece), [4]);
});

const way = (pages, cost = 0) => ({ pages, cost, breaks: [] });
const price = (n) => n * 10;
/** Tries needing these numbers of pages, a step of tightening each. */
const tries = (...pages) => pages.map((p, step) => ({ step, ways: [way(p, 5), way(p + 1, 1)] }));

test("nothing is tightened unless fewer pages were chosen", () => {
  const as = plan(tries(13, 12, 8), price);
  assert.deepEqual([as.step, as.pages, as.spare, as.way.pages], [0, 16, 3, 14]);
  assert.deepEqual([plan(tries(13, 12, 8), price, { pages: 12 }).step, plan(tries(13, 12, 8), price, { pages: 8 }).step], [1, 2]);
  // Chosen before the text grew: as far as it can be, and said so.
  const missed = plan(tries(17, 13, 12), price, { pages: 8 });
  assert.deepEqual([missed.pages, missed.missed], [12, true]);
  // Shorter now than was asked: left as it falls.
  assert.deepEqual([plan(tries(7, 6), price, { pages: 12 }).step, plan(tries(7, 6), price, { pages: 12 }).pages], [0, 8]);
});

test("pictures take blank pages, never another sheet", () => {
  const one = plan(tries(13), price, { art: 3 });
  assert.deepEqual([one.art, one.way.pages], [3, 13]);
  assert.equal(plan(tries(15), price, { art: 3 }).art, 1);
  assert.equal(plan(tries(16), price, { art: 1 }).art, 0);
});

test("one blank page takes a picture, three are condensed, two go either way", () => {
  const to = (...pages) => {
    const { list, suggested, tooFew } = choices(tries(...pages), price);
    return [list.map((c) => c.to), suggested && suggested.to, tooFew];
  };
  assert.deepEqual(to(11, 8), [[null, 8], null, 4]);
  assert.equal(choices(tries(11, 8), price).suggested.to, null); // as it falls
  assert.deepEqual(to(13, 12, 9), [[null, 12], 12, 8]);
  assert.equal(choices(tries(14, 12), price).suggested, null); // neither
  assert.deepEqual(to(12, 10, 8), [[null, 8], null, 4]); // 12 to 8
  assert.equal(choices(tries(13), price).suggested.to, null); // can't be
});

test("the same pages, tightened, are offered where they break much better", () => {
  const bad = [{ step: 0, ways: [way(12, 200)] }, { step: 1, ways: [way(12, 5)] }];
  const { list } = choices(bad, price);
  assert.deepEqual(list.map((c) => [c.to, c.step]), [[null, 0], [12, 1]]);
  bad[1].ways[0].cost = 180;
  assert.equal(choices(bad, price).list.length, 1);
});

test("nothing is tightened further than the sheets need", () => {
  // 9 pages, to go on 8: not on to 6, though that breaks a little better.
  const more = [{ step: 0, ways: [way(9)] }, { step: 1, ways: [way(8, 30)] }, { step: 2, ways: [way(6, 0)] }];
  const to8 = plan(more, price, { pages: 8 });
  assert.deepEqual([to8.step, to8.way.pages], [1, 8]);
  // 8 pages are two sheets, and so are 6: not offered.
  const same = [{ step: 0, ways: [way(8, 200)] }, { step: 1, ways: [way(6, 0)] }];
  assert.deepEqual(choices(same, price).list.map((c) => c.to), [null]);
  assert.equal(plan(same, price, { pages: 8 }).step, 0);
});

test("two lines are made one only where both fit", () => {
  const lines = (...w) => w.map((width) => ({ width, room: 100 }));
  assert.deepEqual(pairing(lines(40, 40, 40, 40), 10), [0, 2]);
  assert.deepEqual(pairing(lines(60, 60, 30, 30), 10), [1]);
  assert.deepEqual(pairing(lines(40, Infinity, 40), 10), []);
});

test("parts that each start a page are put together", () => {
  const all = together([[way(1, 0)], [way(3, 9), way(4, 2)], [way(1, 0)]]);
  assert.deepEqual(all.map((w) => [w.pages, w.cost]), [[5, 9], [6, 2]]);
});

test("what was done is said once", () => {
  const steps = stepsFor(["text"]);
  assert.deepEqual(saysOf(steps, 0), []);
  assert.deepEqual(saysOf(steps, steps.length - 1), ["hymns as paragraphs", "prayers as paragraphs", "less space"]);
});
