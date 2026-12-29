// Choosing the font of the bulletin and script, and of their headers: for one
// service in the Bulletin tab, where the page changes with each font tried,
// and the parish's usual in Parish details. The fonts are the app's own
// (crates/episco-core/src/fonts.rs).

import { app, call, el } from "/js/control/util.js";

/** Garamond as it always was, and headers in the text's font (fonts.rs). */
const USUAL = "garamond";
const SAME = "same";
const GARAMOND = 'Garamond, "EB Garamond", Georgia, serif';

let fonts = null;
const load = async () => (fonts ??= (await call("bulletin_fonts")) ?? null) ?? [];

const cssOf = (f) => (f ? `"${f.family}", ${f.kind === "sans" ? "sans-serif" : "serif"}` : GARAMOND);

/** How much room a font takes beside Garamond, in words. */
export function roomOf(width) {
  const more = Math.round((width - 1) * 100);
  return more < 3 ? "As wide as Garamond" : `${more}% wider`;
}

/** What a choice is called, and its font. */
function named(list, value) {
  const f = list.find((x) => x.key === value);
  if (f) return { label: f.family, css: cssOf(f) };
  return value === SAME ? { label: "Same as the text", css: "inherit" } : { label: "Garamond", css: GARAMOND };
}

const FIRST = {
  text: [USUAL, "As always: Word's own Garamond in Word files, so pages can differ a little from the app's"],
  heads: [SAME, "One font throughout"],
};

/** The fonts to choose from, each a button in itself: for the text or the
 *  headers (`what`), `value` chosen, `usual` the parish's (if to be marked). */
function choices(list, what, value, usual, onpick) {
  const choice = (key, ...notes) => {
    const n = named(list, key);
    return el(
      "button.font",
      { type: "button", dataset: { font: key }, "aria-pressed": String(key === value), onclick: () => onpick(key) },
      el("b", { style: { fontFamily: n.css } }, n.label),
      el("small", {}, [key === usual && "The parish's usual", ...notes].filter(Boolean).join(" · ")),
    );
  };
  const group = (kind) => list.filter((f) => f.kind === kind).map((f) => choice(f.key, f.suggested && "★ Suggested", f.note, roomOf(f.width)));
  return [
    el("div.fonts", {}, choice(...FIRST[what])),
    el("h4", {}, "Serif"),
    el("div.fonts", {}, group("serif")),
    el("h4", {}, "Sans serif"),
    el("div.fonts", {}, group("sans")),
  ];
}

/** The font chosen, on the button that opens the list. */
function label(button, list, value) {
  const n = named(list, value);
  button.textContent = n.label;
  button.style.fontFamily = n.css;
}

/** A field of Parish details: `{ node, value }`, with the list in a dialog. */
async function picker(what, title, value) {
  const list = await load();
  const out = { value };
  const open = () => {
    const close = () => {
      overlay.remove();
      document.removeEventListener("keydown", keys, true);
      out.node.focus();
    };
    const keys = (e) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      close();
    };
    const pick = (key) => {
      out.value = key;
      label(out.node, list, key);
      close();
    };
    const overlay = el(
      "div.modal-overlay",
      { onmousedown: (e) => e.target === overlay && close() },
      el(
        "div.modal.wide.font-list",
        { role: "dialog", "aria-label": title },
        el("h3", {}, title),
        el("p.muted.small", {}, "To see a font on the page, try it in the Bulletin tab. A wider font can need more pages."),
        ...choices(list, what, out.value, null, pick),
        el("div.modal-actions", {}, el("button", { type: "button", onclick: close }, "Cancel")),
      ),
    );
    document.addEventListener("keydown", keys, true);
    document.body.append(overlay);
    overlay.querySelector('[aria-pressed="true"]')?.focus();
  };
  out.node = el("button.font-pick", { type: "button", onclick: open, title: "Choose a font" });
  label(out.node, list, value);
  return out;
}

/** The two fields of Parish details; `value()`: what to keep. */
export async function parishFonts(info) {
  const text = await picker("text", "Font of the bulletin and script", info.font ?? USUAL);
  const heads = await picker("heads", "Font of the headers", info.header_font ?? SAME);
  return {
    text: text.node,
    heads: heads.node,
    value: () => ({ font: text.value === USUAL ? null : text.value, header_font: heads.value === SAME ? null : heads.value }),
  };
}

/** The Bulletin tab's choice for the open service: its buttons for the
 *  toolbar (`nodes`), and the list, beside the page (`panel`), which stays
 *  open while fonts are tried. `show(service, parish)`: what is chosen. */
export function serviceFonts() {
  let list = [];
  let what = null; // the list open: "text" or "heads"
  let now = { text: USUAL, heads: SAME };
  let usual = { ...now };
  const TITLES = { text: "Font", heads: "Header font" };
  const panel = el("aside.font-panel.font-list", { hidden: true });
  const button = (k, title) => el("button.font-pick", { type: "button", title, disabled: true, "aria-expanded": "false", onclick: () => open(what === k ? null : k) });
  const buttons = {
    text: button("text", "The font of this service's bulletin and script (the parish's usual one is in Parish details)"),
    heads: button("heads", "The font of the title and the section headings"),
  };
  const draw = () => {
    for (const k of ["text", "heads"]) {
      label(buttons[k], list, now[k]);
      buttons[k].setAttribute("aria-expanded", String(what === k));
    }
    for (const b of panel.querySelectorAll("[data-font]")) b.setAttribute("aria-pressed", String(b.dataset.font === now[what]));
  };
  const open = (k) => {
    const from = what;
    what = k;
    panel.hidden = !k;
    if (k) {
      panel.setAttribute("aria-label", TITLES[k]);
      panel.replaceChildren(
        el("div.font-panel-head", {}, el("h3", {}, TITLES[k]), el("button.small", { type: "button", title: "Close", onclick: () => open(null) }, "✕")),
        ...choices(list, k, now[k], usual[k], pick),
      );
    }
    draw();
    if (k) panel.querySelector('[aria-pressed="true"]')?.focus();
    else if (from) buttons[from].focus();
  };
  const pick = async (key) => {
    const was = now;
    now = { ...now, [what]: key };
    draw();
    // The parish's own: no choice of this service's.
    const own = (k) => (now[k] === usual[k] ? null : now[k]);
    if ((await call("set_service_fonts", { font: own("text"), headerFont: own("heads") })) === undefined) {
      now = was;
      draw();
    }
  };
  panel.addEventListener("keydown", (e) => {
    if (e.key === "Escape") return open(null);
    // Up and down through the list.
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    const all = [...panel.querySelectorAll("[data-font]")];
    const at = all.indexOf(document.activeElement);
    if (!step || at < 0) return;
    e.preventDefault();
    all[at + step]?.focus();
  });
  return {
    nodes: [
      el("div.field.inline", {}, el("span", {}, "Font"), buttons.text),
      el("div.field.inline", {}, el("span", {}, "Headers"), buttons.heads),
    ],
    panel,
    async show(service, parish) {
      list = await load();
      const next = { text: parish.font ?? USUAL, heads: parish.header_font ?? SAME };
      const moved = next.text !== usual.text || next.heads !== usual.heads;
      usual = next;
      now = { text: service?.font ?? usual.text, heads: service?.header_font ?? usual.heads };
      const off = !service || app.readonly;
      buttons.text.disabled = buttons.heads.disabled = off;
      if (what && off) open(null);
      else if (what && moved) open(what);
      else draw();
    },
  };
}
