// Making the bulletin take less room, a step at a time, the least noticed
// first: two lines of a hymn or a prayer made one, less space, all their
// lines run on, smaller text. Each step adds to those before it; `over`: what
// it leaves nothing of.

export const STEPS = [
  { says: "", price: 0 },
  { says: "hymns two lines to one", price: 10, needs: "pairs", dom: (doc) => pairs(doc, HYMNS, " / ") },
  { says: "prayers two lines to one", price: 20, needs: "pairs", dom: (doc) => pairs(doc, PRAYERS, " ") },
  { says: "a little less space", price: 40, needs: "space", vars: { "--gap": 0.75, "--lead": 1.2 } },
  { says: "hymns as paragraphs", over: "hymns two lines to one", price: 65, needs: "lines", dom: hymns },
  { says: "prayers as paragraphs", over: "prayers two lines to one", price: 85, needs: "lines", dom: prayers },
  { says: "less space", over: "a little less space", price: 115, needs: "space", vars: { "--gap": 0.55, "--lead": 1.14, "--music": "88%" } },
  { says: "text 11½ pt", price: 160, needs: "text", vars: { "--text": "11.5pt" } },
  { says: "text 11 pt", over: "text 11½ pt", price: 210, needs: "text", vars: { "--text": "11pt" } },
];

/** A hymn's stanzas (a psalm's verses keep their lines: they are said by
 *  halves), and what is said: prayers, creeds and canticles. */
const HYMNS = ".verse.level > .said";
const PRAYERS = ".speech > .said";

/** The steps there are but for those in `without` ("pairs", "space", "lines",
 *  "text"). */
export const stepsFor = (without = []) => STEPS.filter((s) => !s.needs || !without.includes(s.needs));

/** What was done to get to step `n` of `steps`, in words. */
export function saysOf(steps, n) {
  const done = steps.slice(1, n + 1);
  return done.filter((s) => !done.some((d) => d.over === s.says)).map((s) => s.says);
}

export function take(doc, step) {
  step.dom?.(doc);
  for (const [k, v] of Object.entries(step.vars ?? {})) doc.style.setProperty(k, v);
}

/** Which of a text's lines (`{ width, room }`) are joined to the one after
 *  them: two at a time, where both fit on one line with `gap` between. */
export function pairing(lines, gap) {
  const joined = [];
  for (let i = 0; i + 1 < lines.length; i++) {
    if (lines[i].width + gap + lines[i + 1].width <= lines[i].room) joined.push(i++);
  }
  return joined;
}

/** Notes on a piece which of its lines were joined ("all", or by number), for
 *  the Word file (docx.rs `Joined`). */
function note(box, lines, between) {
  Object.assign(box.parentElement.dataset, { joined: lines, between });
}

/** Two lines made one, `between` them, wherever they fit. */
function pairs(doc, texts, between) {
  // All measured, then all joined: the page is laid out only once.
  const found = [...doc.querySelectorAll(texts)].map((box) => {
    const own = [...box.querySelectorAll(":scope > .ln")];
    const brs = own.length ? [] : [...box.querySelectorAll(":scope > br")];
    const right = box.getBoundingClientRect().right;
    const measured = (range) => {
      const r = range.getBoundingClientRect();
      // One already on two lines is not joined to another.
      const tall = r.height > 1.8 * parseFloat(getComputedStyle(box).fontSize);
      return { width: tall ? Infinity : r.width, room: right - r.left - 1 };
    };
    const range = document.createRange();
    let lines;
    if (own.length) {
      lines = own.map((l) => {
        range.selectNodeContents(l);
        return l.querySelector(".tail") ? { width: Infinity, room: 0 } : measured(range);
      });
    } else {
      lines = [null, ...brs].map((br, i) => {
        if (br) range.setStartAfter(br);
        else range.setStart(box, 0);
        if (brs[i]) range.setEndBefore(brs[i]);
        else range.setEnd(box, box.childNodes.length);
        return measured(range);
      });
    }
    return { box, own, brs, joined: pairing(lines, between.length * 5) };
  });
  for (const { box, own, brs, joined } of found) {
    if (joined.length) note(box, joined.join(), between);
    for (const i of joined) {
      if (own.length) own[i].append(between, ...own[i + 1].childNodes), own[i + 1].remove();
      else brs[i].replaceWith(between);
    }
  }
}

/** The lines (`.ln`) of `box` made one, `between` them. */
function runOn(box, between) {
  const lines = [...box.querySelectorAll(":scope > .ln")];
  if (lines.length < 2) return;
  for (const l of lines.slice(1)) lines[0].append(between, ...l.childNodes), l.remove();
  lines[0].style.setProperty("--in", 0);
  lines[0].classList.add("run-on");
}

/** A hymn's stanza as a paragraph, a stroke between its lines. */
function hymns(doc) {
  for (const s of doc.querySelectorAll(HYMNS)) {
    note(s, "all", " / ");
    runOn(s, " / ");
  }
}

/** A prayer, creed or canticle printed line by line, as a paragraph. */
function prayers(doc) {
  for (const s of doc.querySelectorAll(PRAYERS)) {
    note(s, "all", " ");
    runOn(s, " ");
    for (const br of s.querySelectorAll("br")) br.replaceWith(" ");
  }
}
