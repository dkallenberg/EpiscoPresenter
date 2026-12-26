import assert from "node:assert/strict";
import { test } from "node:test";
import "./setup.mjs";

const { saveWords, sizeWords } = await import("/js/control/servicefile.js");
const file = (path, problem) => ({ path, problem, used_by: ["Hymn"], bulletin_only: false });

test("sizes in plain words", () => {
  assert.deepEqual([10, 24.6e6, 999e6, 1.44e9].map(sizeWords), ["less than 1 MB", "25 MB", "999 MB", "1.4 GB"]);
});

test("a whole service of an ordinary size is saved without a question", () => {
  assert.equal(saveWords("T", { files: [], deck_missing: false, size: 20e6 }), null);
});

test("what can't go in the file is named", () => {
  const words = saveWords("T", { files: [file("library:media/a.png", "missing"), file("/Desktop/b.png", "only_here")], deck_missing: true, size: 1 });
  assert.match(words, /^The file for “T” won't have everything[\s\S]*Not found:\n• a\.png \(Hymn\)[\s\S]*can't be put in:\n• b\.png \(Hymn\)[\s\S]*Google Slides/);
  assert.ok(!words.includes("GB"));
});

test("large files are said to be, and those some sticks can't hold", () => {
  const large = saveWords("T", { files: [], deck_missing: false, size: 1.4e9 });
  assert.match(large, /^Save “T” as a file\?\n\nThe file will be about 1\.4 GB/);
  assert.ok(!large.includes("FAT32"));
  assert.match(saveWords("T", { files: [], deck_missing: false, size: 5e9 }), /5\.0 GB[\s\S]*FAT32/);
});
