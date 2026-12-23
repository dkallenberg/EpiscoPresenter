import assert from "node:assert/strict";
import { test } from "node:test";
import "./setup.mjs";

const { friendly, nextPosition, slideCount, slideSummary, titleCase } = await import("/js/control/util.js");
const { hostOf } = await import("/js/control/connection.js");
const { tabletWords } = await import("/js/control/remote.js");
const { psalmSides, verseSide, verseColor } = await import("/js/sides.js");
const { parseDeck } = await import("/js/deck.js");

const liturgy = (slides) => ({ content: { kind: "liturgy", slides: Array(slides).fill({ blocks: [] }) } });
const deck = { content: { kind: "announcements" } };

test("Next goes through every slide, then stops", () => {
  const service = { cues: [liturgy(2), deck, liturgy(0)] };
  const seen = [];
  for (let at = nextPosition(service, null); at; at = nextPosition(service, at)) seen.push([at.cue, at.slide]);
  assert.deepEqual(seen, [[0, 0], [0, 1], [1, 0], [2, 0]]);
  assert.equal(nextPosition({ cues: [] }, null), null);
  assert.equal(nextPosition(null, null), null);
  assert.equal(slideCount(liturgy(0)), 1);
});

test("a slide is named by its words, not its rubric", () => {
  const p = (role, text) => ({ kind: "paragraph", role, lines: [[{ text }]] });
  assert.equal(slideSummary({ blocks: [p("Rubric", "All stand."), p("Celebrant", "The Lord be with you.")] }), "The Lord be with you.");
  assert.equal(slideSummary(null), "");
});

test("errors say what to do next", () => {
  assert.match(friendly("Error: no service is open"), /^No service is open\. Open a service first/);
  assert.match(friendly("invalid service plan: x"), /damaged/);
  // A newer version's service already says to update.
  const newer = "this service was saved by a newer version of the apps. Update this computer: ⚙ Settings → Updates…";
  assert.equal(friendly(newer), newer.replace("this", "This"));
  assert.equal(friendly(""), "Something went wrong.");
});

test("the sanctuary computer's address, from its sync address", () => {
  assert.equal(hostOf("ws://192.168.1.20:7878/ws"), "192.168.1.20");
  assert.equal(hostOf("ws://Mac-mini.local:9000/ws"), "Mac-mini.local:9000");
  assert.equal(hostOf(null), "");
});

test("tablets connected, in words", () => {
  assert.equal(tabletWords({ remotes: [] }), "");
  assert.equal(tabletWords({ remotes: ["a"] }), " · 1 tablet");
  assert.equal(tabletWords({ remotes: ["a", "b"] }), " · 2 tablets");
});

test("a psalm's sides take turns", () => {
  const sides = psalmSides({ meta: { extra: [["sides", "left"], ["left_color", "blue"]] } });
  assert.deepEqual(sides, { first: "left", right: "red", left: "blue" });
  const verse = (bold) => ({ lines: [[{ text: "Words", bold }]] });
  assert.equal(verseSide(sides, verse(false)), "left");
  assert.equal(verseSide(sides, verse(true)), "right");
  assert.equal(verseColor(sides, verse(false)), "#1f5fbf");
  assert.equal(psalmSides({ meta: {} }), null);
});

test("Google Slides links", () => {
  assert.ok(parseDeck("https://docs.google.com/presentation/d/abc123_-x/edit#slide=id.p"));
  assert.ok(!parseDeck("https://example.org/"));
});

test("titles", () => assert.equal(titleCase("opening_hymn"), "Opening Hymn"));
