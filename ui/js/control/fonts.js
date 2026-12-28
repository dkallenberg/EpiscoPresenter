// Choosing the font of the bulletin and script, and of their headers: in
// Parish details, and for one service in Service settings → Bulletin. The
// fonts are the app's own (crates/episco-core/src/fonts.rs).

import { app, call, el } from "/js/control/util.js";

/** Garamond as it always was, and headers in the text's font (fonts.rs). */
const USUAL = "garamond";
const SAME = "same";
const GARAMOND = 'Garamond, "EB Garamond", Georgia, serif';

let fonts = null;
const load = async () => (fonts ??= (await call("bulletin_fonts")) ?? null) ?? [];

const cssOf = (f) => (f ? `"${f.family}", ${f.kind === "sans" ? "sans-serif" : "serif"}` : GARAMOND);

/** How much room a font takes, in words. */
export function roomOf(width) {
  const more = Math.round((width - 1) * 100);
  return more < 3 ? "About as wide as Garamond" : `${more}% wider than Garamond`;
}

/** What a choice is called, and its font. `parish`: the parish's choice,
 *  where "" means that. */
function named(list, value, parish) {
  const f = list.find((x) => x.key === value);
  if (f) return { label: f.family, css: cssOf(f) };
  if (value === SAME) return { label: "Same as the text", css: "inherit" };
  if (value === "" && parish != null) {
    const p = named(list, parish, null);
    return { label: `The parish's (${p.label === "Same as the text" ? "same as the text" : p.label})`, css: p.css };
  }
  return { label: "Garamond", css: GARAMOND };
}

/** A field to choose a font: `{ node, value }`. `first`: the choices before
 *  the fonts, as `[value, note]`; `parish`: the parish's own choice, for a
 *  service's. */
async function picker({ title, value, first, parish = null }) {
  const list = await load();
  const out = { value };
  const show = () => {
    const n = named(list, out.value, parish);
    node.textContent = n.label;
    node.style.fontFamily = n.css;
  };
  const open = () => {
    const close = () => {
      overlay.remove();
      document.removeEventListener("keydown", keys, true);
      node.focus();
    };
    const keys = (e) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      close();
    };
    const choice = (key, note, tag = null) => {
      const n = named(list, key, parish);
      return el(
        "button.font",
        { type: "button", "aria-pressed": String(key === out.value), onclick: () => ((out.value = key), show(), close()) },
        el("b", { style: { fontFamily: n.css } }, n.label),
        el("small", {}, [tag, note].filter(Boolean).join(" · ")),
      );
    };
    const group = (kind) => list.filter((f) => f.kind === kind).map((f) => choice(f.key, [f.note, roomOf(f.width)].filter(Boolean).join(" · "), f.suggested ? "★ Suggested" : null));
    const overlay = el(
      "div.modal-overlay",
      { onmousedown: (e) => e.target === overlay && close() },
      el(
        "div.modal.wide.font-list",
        { role: "dialog", "aria-label": title },
        el("h3", {}, title),
        el("p.muted.small", {}, "A wider font can need more pages. Word files and PDFs have the font chosen in them, so they look the same on any computer."),
        el("div.fonts", {}, first.map(([v, note]) => choice(v, note))),
        el("h4", {}, "Serif"),
        el("div.fonts", {}, group("serif")),
        el("h4", {}, "Sans serif"),
        el("div.fonts", {}, group("sans")),
        el("div.modal-actions", {}, el("button", { type: "button", onclick: close }, "Cancel")),
      ),
    );
    document.addEventListener("keydown", keys, true);
    document.body.append(overlay);
    (overlay.querySelector('[aria-pressed="true"]') ?? overlay.querySelector("button.font"))?.focus();
  };
  const node = el("button.font-pick", { type: "button", onclick: open, title: "Choose a font" });
  show();
  out.node = node;
  return out;
}

const GARAMOND_NOTE = "As always: Word's own Garamond in Word files, so pages can differ a little from the app's";

/** The two fields of Parish details; `value()`: what to keep. */
export async function parishFonts(info) {
  const text = await picker({ title: "Font of the bulletin and script", value: info.font ?? USUAL, first: [[USUAL, GARAMOND_NOTE]] });
  const heads = await picker({ title: "Font of the headers", value: info.header_font ?? SAME, first: [[SAME, "One font throughout"]] });
  return {
    text: text.node,
    heads: heads.node,
    value: () => ({ font: text.value === USUAL ? null : text.value, header_font: heads.value === SAME ? null : heads.value }),
  };
}

/** The open service's own fonts: its fields (`nodes`), and `save()`, which
 *  resolves false if refused. */
export async function serviceFonts() {
  const parish = (await call("parish_get")) ?? {};
  const s = app.service;
  if (!s) return null;
  const was = { font: s.font ?? "", header_font: s.header_font ?? "" };
  const usual = { font: parish.font ?? USUAL, heads: parish.header_font ?? SAME };
  const text = await picker({
    title: "Font of this service's bulletin and script",
    value: was.font,
    parish: usual.font,
    first: [["", "Follows Parish details"], ...(usual.font === USUAL ? [] : [[USUAL, GARAMOND_NOTE]])],
  });
  const heads = await picker({
    title: "Font of this service's headers",
    value: was.header_font,
    parish: usual.heads,
    first: [["", "Follows Parish details"], ...(usual.heads === SAME ? [] : [[SAME, "One font throughout"]])],
  });
  const field = (label, node) => el("div.field", {}, el("span", {}, label), node);
  return {
    nodes: [field("Font of the bulletin and script", text.node), field("Font of the headers (the title and section headings)", heads.node)],
    save: async () => {
      if (text.value === was.font && heads.value === was.header_font) return true;
      return (await call("set_service_fonts", { font: text.value || null, headerFont: heads.value || null })) !== undefined;
    },
  };
}
