// "Print pages" (a trial): the open service's bulletin on its real pages, and
// a PDF made of those same pages by the app itself, without Word.

import { assetUrl, listen, setLibraryRoot } from "/js/bridge.js";
import { call, debounce, toast } from "/js/control/util.js";
import { blanksFor, layOut } from "/js/print/sheets.js";
import { saysOf } from "/js/print/tighten.js";

const $ = (id) => document.getElementById(id);
const host = $("sheets");
const save = $("save");
const pageRule = document.createElement("style");
document.head.append(pageRule);

let laid = null; // what layOut returned, with whether there is a back page
let turn = 0;
let saving = false;

// What may be done to save paper, kept on this computer.
const KEEP = "print.fit";
const allowed = { lines: true, space: true, text: true };
try {
  Object.assign(allowed, JSON.parse(localStorage.getItem(KEEP) ?? "{}"));
} catch (e) {}
for (const box of document.querySelectorAll("[data-fit]")) {
  box.checked = allowed[box.dataset.fit];
  box.addEventListener("change", () => {
    allowed[box.dataset.fit] = box.checked;
    try {
      localStorage.setItem(KEEP, JSON.stringify(allowed));
    } catch (e) {}
    draw();
  });
}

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

async function draw() {
  if (saving) return later();
  const mine = ++turn;
  save.disabled = true;
  const html = await call("bulletin_html", { kind: "bulletin" });
  if (mine !== turn) return;
  if (html == null) {
    laid = null;
    host.replaceChildren();
    $("count").textContent = "No bulletin to show: open a service first.";
    $("warnings").textContent = "";
    return;
  }
  let missing = [];
  const make = async () => {
    const holder = document.createElement("div");
    holder.innerHTML = html;
    const doc = holder.querySelector("article.doc");
    missing = await ready(doc);
    return doc;
  };
  // Laid out apart, then shown: the pages before stay until then.
  const next = document.createElement("div");
  next.className = "laying";
  document.body.append(next);
  let made;
  try {
    made = await layOut(make, next, allowed);
  } finally {
    next.remove();
  }
  if (mine !== turn || saving) return saving ? later() : undefined;
  const top = scrollY;
  host.replaceChildren(...made.sheets);
  laid = { ...made, back: Boolean(host.querySelector("footer.back")) };
  const pages = laid.sheets.length;
  const blank = blanksFor(pages);
  // The back page stays on the back: the blank pages go before it.
  for (let i = 0; i < blank; i++) {
    const b = document.createElement("div");
    b.className = "sheet blank";
    b.style.width = `${laid.size.width}px`;
    b.style.height = `${laid.size.height}px`;
    b.textContent = "Blank page";
    if (laid.back && pages > 1) laid.sheets.at(-1).before(b);
    else host.append(b);
  }
  pageRule.textContent = `@page { size: ${laid.size.width / 96}in ${laid.size.height / 96}in; margin: 0; }`;
  fitWindow();
  scrollTo(0, top);
  $("count").textContent = `${plural(pages, "page")} · ${plural((pages + blank) / 4, "sheet")}, folded${blank ? ` · ${plural(blank, "blank page")}` : ""}`;
  const done = saysOf(laid.steps, laid.step);
  const saved = Math.ceil(laid.loose / 4) - (pages + blank) / 4;
  $("fitted").textContent = done.length ? `${saved ? `Saves ${plural(saved, "sheet")}` : "Better page breaks"}: ${done.join(", ")}` : "";
  const texts = host.querySelectorAll(".missing").length;
  $("warnings").textContent = [
    texts && `${plural(texts, "reading")} without its text`,
    missing.length && `Not found: ${missing.join(", ")}`,
    laid.tooLong.length && `More than fits on page ${laid.tooLong.join(", ")}: what is over is cut off`,
  ].filter(Boolean).join(" · ");
  save.disabled = false;
}
const later = debounce(draw, 400);

/** Two pages side by side where there is room, else one. */
function fitWindow() {
  if (laid) host.classList.toggle("single", document.documentElement.clientWidth < laid.size.width * 2 + 50);
}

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

addEventListener("resize", fitWindow);
listen("episco://service", (service) => {
  setLibraryRoot(service?.library_root);
  later();
});
listen("episco://parish", later);
// Back from changing the back page in Word: show the change.
addEventListener("focus", () => host.querySelector(".from-word") && later());

const snap = await call("get_snapshot");
setLibraryRoot(snap?.service?.library_root);
draw();
