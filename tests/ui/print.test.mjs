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

const { choose, pick, places, together } = await import("/js/print/breaks.js");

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

test("the fewest sheets, then the best breaks with the least tightening", () => {
  const way = (pages, cost) => ({ pages, cost, breaks: [] });
  const price = (n) => n * 10;
  // The second step saves a sheet; the third only costs.
  assert.equal(pick([{ step: 0, ways: [way(5, 0)] }, { step: 1, ways: [way(4, 50)] }, { step: 2, ways: [way(4, 45)] }], price).step, 1);
  // Blank pages are there anyway: better breaks may use them.
  assert.equal(pick([{ step: 0, ways: [way(2, 90), way(3, 5)] }], price).way.pages, 3);
  const all = together([[way(1, 0)], [way(3, 9), way(4, 2)], [way(1, 0)]]);
  assert.deepEqual(all.map((w) => [w.pages, w.cost]), [[5, 9], [6, 2]]);
});
