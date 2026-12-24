// "Print pages" (a trial): the open service's bulletin on its real pages, and
// a PDF made of those same pages by the app itself, without Word.

import { assetUrl, listen, setLibraryRoot } from "/js/bridge.js";
import { call, debounce, el, toast } from "/js/control/util.js";
import { choices, plan } from "/js/print/breaks.js";
import { blanksFor, layOut, survey } from "/js/print/sheets.js";
import { saysOf } from "/js/print/tighten.js";

const $ = (id) => document.getElementById(id);
const host = $("sheets");
const save = $("save");
const word = $("word");
const pageRule = document.createElement("style");
document.head.append(pageRule);

let service = null; // the open service, with what was chosen (`bulletin_fit`)
let html = null; // its bulletin
let laid = null; // its sheets, their size, and whether there is a back page
let turn = 0;
let saving = false;

const plural = (n, what) => `${n} ${what}${n === 1 ? "" : "s"}`;

/** Every picture and font there, so that nothing moves afterwards. */
async function ready(doc) {
  const missing = [];
  await Promise.all(
    [...doc.querySelectorAll("img")].map(async (img) => {
      if (img.dataset.path) img.src = assetUrl(null, img.dataset.path);
      await img.decode().catch(() => missing.push(img.dataset.path?.split(/[\\/]/).pop() ?? "a picture"));
    }),
  );
  await Promise.all(["", "bold ", "italic ", "italic bold "].map((s) => document.fonts.load(`${s}12pt Garamond`, "aé—ā")));
  await document.fonts.ready;
  return missing;
}

/** What was chosen for this bulletin: the pages to condense it to (none: as
 *  it falls), what may not be done for that, and pictures for blank pages. */
const chosen = () => ({ pages: null, without: [], art: [], ...service?.bulletin_fit });

/** Runs `work` with a place out of sight to lay pages out in. */
async function apart(work) {
  const place = el("div.laying");
  document.body.append(place);
  try {
    return await work(place);
  } finally {
    place.remove();
  }
}

let missing = [];
/** The bulletin's text, its pictures loaded. */
async function make() {
  const holder = document.createElement("div");
  holder.innerHTML = html;
  const doc = holder.querySelector("article.doc");
  missing = await ready(doc);
  return doc;
}

/** A page with a picture, in place of a blank one. */
async function artSheet(path, size) {
  const img = el("img", { alt: "" });
  img.src = assetUrl(null, path);
  const there = await img.decode().then(() => true, () => false);
  const sheet = el("div.sheet.art", { style: { width: `${size.width}px`, height: `${size.height}px` } }, img);
  return { sheet, there, path };
}

async function draw() {
  if (saving) return later();
  const mine = ++turn;
  save.disabled = word.disabled = true;
  const now = await call("bulletin_html", { kind: "bulletin" });
  if (mine !== turn) return;
  html = now;
  $("fit").disabled = html == null;
  if (html == null) {
    laid = null;
    host.replaceChildren();
    $("count").textContent = "No bulletin to show: open a service first.";
    $("warnings").textContent = "";
    return;
  }
  const fit = chosen();
  // Laid out apart, then shown: the pages before stay until then.
  const made = await apart(async (place) => {
    const seen = await survey(make, place, fit.without);
    const planned = plan(seen.tries, seen.price, { pages: fit.pages, art: fit.art.length });
    const out = await layOut(make, place, seen, planned);
    out.sheets.forEach((s) => s.remove());
    const art = await Promise.all(fit.art.slice(0, planned.art).map((p) => artSheet(p, seen.size)));
    return { ...seen, ...out, planned, art };
  });
  if (mine !== turn || saving) return saving ? later() : undefined;
  missing.push(...made.art.filter((a) => !a.there).map((a) => a.path.split(/[\\/]/).pop()));
  const top = scrollY;
  const back = made.sheets.at(-1).querySelector("footer.back") && made.sheets.length > 1;
  // The back page stays on the back: pictures and blank pages go before it.
  made.sheets.splice(back ? -1 : made.sheets.length, 0, ...made.art.map((a) => a.sheet));
  made.sheets.at(-1).classList.add("last");
  host.replaceChildren(...made.sheets);
  laid = { ...made, back: Boolean(back) };
  const pages = laid.sheets.length;
  const blank = blanksFor(pages);
  for (let i = 0; i < blank; i++) {
    const b = el("div.sheet.blank", { style: { width: `${laid.size.width}px`, height: `${laid.size.height}px` } },
      el("div", {}, "Blank page"), el("button", { onclick: () => openFit() }, "Fit to pages…"));
    if (laid.back) laid.sheets.at(-1).before(b);
    else host.append(b);
  }
  pageRule.textContent = `@page { size: ${laid.size.width / 96}in ${laid.size.height / 96}in; margin: 0; }`;
  fitWindow();
  scrollTo(0, top);
  $("count").textContent = `${plural(pages, "page")} · ${plural((pages + blank) / 4, "sheet")}, folded${blank ? ` · ${plural(blank, "blank page")}` : ""}`;
  const { planned } = laid;
  const done = saysOf(laid.steps, planned.step);
  $("fitted").textContent = done.length ? `Condensed: ${done.join(", ")}` : "";
  const texts = host.querySelectorAll(".missing").length;
  $("warnings").textContent = [
    texts && `${plural(texts, "reading")} without its text`,
    planned.missed && `Too long now for ${fit.pages} pages`,
    fit.art.length > planned.art && `No blank page left for ${plural(fit.art.length - planned.art, "picture")}`,
    missing.length && `Not found: ${missing.join(", ")}`,
    laid.tooLong.length && `More than fits on page ${laid.tooLong.join(", ")}: what is over is cut off`,
  ].filter(Boolean).join(" · ");
  save.disabled = word.disabled = false;
  if (openedFor) doFor();
}
const later = debounce(draw, 400);

/** What the window was opened for, from the Bulletin tab: to save the Word
 *  file or the PDF, or to choose the pages. Done once they are laid out. */
let openedFor = new URLSearchParams(location.search).get("for");
function doFor() {
  const what = openedFor;
  openedFor = null;
  if (what === "word") word.click();
  else if (what === "pdf") save.click();
  else if (what === "fit") openFit();
}

/** Two pages side by side where there is room, else one. */
function fitWindow() {
  if (laid) host.classList.toggle("single", document.documentElement.clientWidth < laid.size.width * 2 + 50);
}

// ---------- Fit to pages ----------

const dialog = $("fit-dialog");
let choice = null; // what is chosen in the dialog, not yet used
let seen = null; // the bulletin measured for it
let asked = 0;

const sheetsOf = (pages) => plural(pages / 4, "sheet");
/** How many of the pages left over the text takes, to break better. */
const spread = (c) => c.way.pages + c.spare - c.pages;
const nameOf = (path) => path.split(/[\\/]/).pop();

/** Opens the dialog, with what is in use now chosen. */
async function openFit() {
  if (!html || dialog.open) return;
  choice = structuredClone(chosen());
  dialog.showModal();
  await measureFit();
}

/** Measures again: what may be done has changed. */
async function measureFit() {
  const mine = ++asked;
  const next = await apart((place) => survey(make, place, choice.without));
  if (mine !== asked) return;
  seen = { ...next, ...choices(next.tries, next.price) };
  // As it falls, when it can't be what was chosen.
  if (!seen.list.some((c) => c.to === choice.pages)) choice.pages = null;
  showFit();
}

function showFit() {
  const { list, tooFew, least, suggested } = seen;
  const asIs = list[0];
  const left = asIs.spare;
  const fewer = list.some((c) => c.pages < asIs.pages);
  $("fit-now").textContent =
    `The text fills ${plural(asIs.pages - left, "page")}, on ${sheetsOf(asIs.pages)} (${asIs.pages} pages). ` +
    (!left ? "No page is left over."
      : left === 1 ? "One page is left over: a picture could go there."
      : left === 2 ? "Two pages are left over: " + (fewer ? "condense, or put pictures there." : "pictures could go there.")
      : fewer ? "Three pages are left over: condensing saves a sheet." : "Three pages are left over.");
  $("fit-pages").replaceChildren(
    ...list.map((c) =>
      el("label.choice", {},
        el("input", { type: "radio", name: "fit-pages", checked: c.to === choice.pages, onchange: () => ((choice.pages = c.to), showFit()) }),
        el("span", {},
          el("b", {}, !c.to ? `Leave at ${c.pages} pages` : c.to === asIs.pages ? `Stay at ${c.to} pages, with better page breaks` : `Condense to ${c.to} pages`),
          c === suggested && left > 0 && el("span.tag", {}, "Suggested"),
          el("small", {}, c.to
            ? `${c.to < asIs.pages ? `Saves ${sheetsOf(asIs.pages - c.to)}. ` : ""}Changes: ${saysOf(seen.steps, c.step).join(", ")}.`
            : `Nothing is made smaller.${spread(c) ? ` ${spread(c) === 1 ? "A page" : `${spread(c)} pages`} left over ${spread(c) === 1 ? "is" : "are"} used so that pages break better.` : ""}`)))),
    tooFew && el("label.choice.off", {},
      el("input", { type: "radio", disabled: true }),
      el("span", {}, el("b", {}, `Condense to ${tooFew} pages`),
        el("small", {}, `Too much text: it needs ${least} pages with everything allowed below.`))) || "",
  );
  const now = list.find((c) => c.to === choice.pages);
  const art = choice.art.slice(0, now.spare);
  $("fit-art-title").textContent = now.spare ? `Left over: ${plural(now.spare, "page")}` : "Left over: none";
  $("fit-art").replaceChildren(
    ...art.map((path, i) =>
      el("div.art-row", {},
        el("img", { src: assetUrl(null, path), alt: "" }),
        el("span.name", {}, nameOf(path)),
        el("button", { type: "button", onclick: () => (choice.art.splice(i, 1), showFit()) }, "Remove"))),
    now.spare > art.length
      ? el("div.art-row", {},
          el("button", { type: "button", onclick: addArt }, "Add a picture…"),
          el("span.name", {}, `${plural(now.spare - art.length, "page")} for pictures or left blank`))
      : "",
  );
  for (const box of dialog.querySelectorAll("[data-fit]")) box.checked = !choice.without.includes(box.dataset.fit);
}

async function addArt() {
  const path = await call("print_pick_art");
  if (!path) return;
  const now = seen.list.find((c) => c.to === choice.pages);
  choice.art = [...choice.art.slice(0, now.spare - 1), path];
  showFit();
}

for (const box of dialog.querySelectorAll("[data-fit]")) {
  box.addEventListener("change", () => {
    choice.without = choice.without.filter((w) => w !== box.dataset.fit);
    if (!box.checked) choice.without.push(box.dataset.fit);
    measureFit();
  });
}
$("fit").addEventListener("click", openFit);
$("fit-cancel").addEventListener("click", () => dialog.close());
$("fit-use").addEventListener("click", async () => {
  dialog.close();
  // The service, changed, comes back and is drawn.
  await call("print_set_fit", { fit: choice });
});

const frame = () => new Promise((r) => requestAnimationFrame(r));

save.addEventListener("click", async () => {
  if (!laid || saving) return;
  save.disabled = true;
  const path = await call("print_pick");
  if (path && laid) {
    saving = true;
    const top = scrollY;
    document.documentElement.classList.add("saving");
    scrollTo(0, 0);
    await frame();
    await frame();
    const { width, height } = laid.size;
    const done = await call("print_save", { path, pages: laid.sheets.length, width, height, backLast: laid.back });
    document.documentElement.classList.remove("saving");
    scrollTo(0, top);
    saving = false;
    if (done !== undefined) toast(`Saved ${String(path).split(/[\\/]/).pop()}. Print it on both sides, flipping on the short edge, then fold.`);
  }
  save.disabled = !laid;
});

word.addEventListener("click", async () => {
  if (!laid || saving) return;
  word.disabled = true;
  const { art } = laid.planned;
  const pages = laid.sheets.length;
  const path = await call("print_word", {
    fitted: { ...laid.fitted, art: chosen().art.slice(0, art), blank: laid.back ? blanksFor(pages) : 0 },
  });
  if (path) toast(`Saved ${nameOf(String(path))}, set for ${pages + blanksFor(pages)} pages. Check the number of pages in Word before printing.`);
  word.disabled = !laid;
});

addEventListener("resize", fitWindow);
listen("episco://print-for", (what) => {
  openedFor = what;
  later();
});
listen("episco://service", (s) => {
  service = s;
  setLibraryRoot(service?.library_root);
  later();
});
listen("episco://parish", later);
// Back from changing the back page in Word: show the change.
addEventListener("focus", () => host.querySelector(".from-word") && later());

const snap = await call("get_snapshot");
service = snap?.service ?? null;
setLibraryRoot(service?.library_root);
draw();
