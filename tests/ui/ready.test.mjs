import assert from "node:assert/strict";
import { test } from "node:test";
import "./setup.mjs";

const { missingWords } = await import("/js/control/ready.js");
const file = (path, problem, used_by = ["Hymn"], bulletin_only = false) => ({ path, problem, used_by, bulletin_only });

test("nothing missing, nothing to ask", () => {
  assert.equal(missingWords("T", { files: [] }), null);
  assert.equal(missingWords("T", undefined), null, "a check that failed doesn't stop anyone");
});

test("missing files are named, with where they are used", () => {
  const words = missingWords("Proper 28", {
    files: [
      file("library:media/a b.png", "missing", ["Hymn", "Psalm", "Creed", "Peace", "Sermon"]),
      file("library:cover.png", "missing", [], true),
      file("library:media/hymn.png", "missing", ["Hymn"], true),
      file("C:\\Users\\x\\film.mp4", "only_here"),
    ],
  });
  assert.match(words, /^“Proper 28” uses files/);
  assert.match(words, /Not found:\n• a b\.png \(Hymn, Psalm, Creed, 2 more\)\n• cover\.png \(the bulletin's cover or back page\)\n• hymn\.png \(Hymn; printed only\)\n\nOnly on this computer/);
  assert.match(words, /• film\.mp4 \(Hymn\)/);
});

test("a long list is cut short", () => {
  const words = missingWords("T", { files: Array.from({ length: 11 }, (_, i) => file(`m/${i}.png`, "missing")) });
  assert.match(words, /• 7\.png \(Hymn\)\n• and 3 more/);
  assert.ok(!words.includes("Only on this computer"));
});

test("a service that can't be opened says why", () => assert.match(missingWords("T", { unreadable: "cue 2: gone" }), /can't be opened[\s\S]*cue 2: gone/));
