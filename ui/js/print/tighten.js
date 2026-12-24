// Making the bulletin take less room, a step at a time, the least noticed
// first: hymns' and prayers' lines run on, then less space, then smaller
// text. Each step adds to those before it.

export const STEPS = [
  { says: "", price: 0 },
  { says: "hymn lines run on", price: 12, needs: "lines", dom: hymns },
  { says: "prayer lines run on", price: 25, needs: "lines", dom: prayers },
  { says: "a little less space", price: 45, needs: "space", vars: { "--gap": 0.75, "--lead": 1.2 } },
  { says: "less space", price: 75, needs: "space", vars: { "--gap": 0.55, "--lead": 1.14, "--music": "88%" } },
  { says: "text 11½ pt", price: 120, needs: "text", vars: { "--text": "11.5pt" } },
  { says: "text 11 pt", price: 170, needs: "text", vars: { "--text": "11pt" } },
];

/** The steps `allowed` (`{ lines, space, text }`) lets be taken. */
export const stepsFor = (allowed) => STEPS.filter((s) => !s.needs || allowed[s.needs]);

/** What was done to get to step `n` of `steps`, in words. */
export function saysOf(steps, n) {
  const done = steps.slice(1, n + 1).map((s) => s.says);
  // "less space" says more than "a little less space"; so do smaller sizes.
  return done.filter((d, i) => !(d === "a little less space" && done.includes("less space")) && !(d === "text 11½ pt" && done.includes("text 11 pt")) && done.indexOf(d) === i);
}

export function take(doc, step) {
  step.dom?.(doc);
  for (const [k, v] of Object.entries(step.vars ?? {})) doc.style.setProperty(k, v);
}

/** The lines (`.ln`) of `box` made one, `between` them. */
function runOn(box, between) {
  const lines = [...box.querySelectorAll(":scope > .ln")];
  if (lines.length < 2) return;
  for (const l of lines.slice(1)) lines[0].append(between, ...l.childNodes), l.remove();
  lines[0].style.setProperty("--in", 0);
  lines[0].classList.add("run-on");
}

/** A hymn's stanza: its lines run on, a stroke between them. (A psalm's
 *  verses keep their lines: they are said by halves.) */
function hymns(doc) {
  for (const s of doc.querySelectorAll(".verse.level > .said")) runOn(s, " / ");
}

/** A prayer, creed or canticle printed line by line: run on as prose. */
function prayers(doc) {
  for (const s of doc.querySelectorAll(".speech > .said")) {
    runOn(s, " ");
    for (const br of s.querySelectorAll("br")) br.replaceWith(" ");
  }
}
