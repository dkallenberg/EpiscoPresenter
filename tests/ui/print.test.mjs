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
