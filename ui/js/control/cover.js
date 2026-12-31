// The bulletin's cover: this service's picture, where it goes, its size and
// its caption. They are in Service settings → Cover and back page, and in a dialog box
// of their own, opened by the button that shows on pointing at the header
// of the Bulletin's preview.

import { assetUrl } from "/js/bridge.js";
import { app, call, el } from "/js/control/util.js";
import { pickMedia } from "/js/control/media.js";
import { popup } from "/js/control/todo.js";

/** Where the bulletin cover's picture goes (bulletin.rs CoverLayout). */
export const COVER_LAYOUTS = [
  ["above", "Logo above the title"],
  ["beside", "Logo beside the title"],
  ["title_page", "Title page: picture at the left"],
  ["title_page_top", "Title page: picture above"],
];

/** Puts the button on the preview's header (shown on hover, or by Tab). */
export function addCoverButton(page) {
  page
    .querySelector("header.cover")
    ?.append(el("button.small.cover-edit", { onclick: () => openCover(), title: "This service's picture, where it goes, its size, and the words above and under it" }, "Edit header image and cover…"));
}

/** Puts "Add …" on the preview's header where there are no words above its
 *  picture, or no caption under it. Clicked, it is an empty line there to
 *  type into: `begin(node, line)` makes it one. Not printed. */
export function addCoverWords(page, begin) {
  const header = page.querySelector("header.cover");
  if (!header) return;
  const chip = (line, label, make) => {
    const b = el(`button.small.cover-add.${line}`, { title: "For this service's bulletin only", onclick: () => (make(), b.remove()) }, label);
    header.append(b);
    return b;
  };
  const img = header.querySelector("img");
  if (!header.querySelector(".cover-above")) {
    chip("above", img ? "+ Add text above the picture" : "+ Add text above the title", () => {
      const p = el("p.cover-above");
      header.prepend(p);
      begin(p, "above");
    });
  }
  if (!img || header.querySelector(".cover-caption")) return;
  const add = chip("caption", "+ Add a caption", () => {
    const p = el("p.cover-caption");
    const side = header.querySelector(".cover-side");
    side ? side.append(p) : img.after(p);
    begin(p, "caption");
  });
  // Under the picture, or over its foot when it reaches the header's.
  const place = () => {
    const h = header.getBoundingClientRect();
    const r = img.getBoundingClientRect();
    add.style.left = `${Math.max(r.left - h.left + r.width / 2, add.offsetWidth / 2)}px`;
    add.style.top = `${Math.min(r.bottom - h.top + 1, h.height - add.offsetHeight - 2)}px`;
  };
  place();
  img.addEventListener("load", () => requestAnimationFrame(place), { once: true });
}

/** The header image and cover dialog, for the open service. */
export async function openCover() {
  const cover = await coverFields();
  if (!cover) return;
  popup({
    title: "Header image and cover",
    about: "For this service's bulletin; also in Service settings → Cover and back page. The parish's logo and its usual cover are in Parish details.",
    help: "Bulletin-and-Script#the-header-image-and-cover",
    body: cover.nodes,
    save: cover.save,
  });
}

/** The open service's cover: its fields (`nodes`), and `save()`, which
 *  keeps what changed and resolves false if something was refused.
 *  `onchange` is told of each change (to save it at once). */
export async function coverFields(onchange = () => {}) {
  const parish = (await call("parish_get")) ?? {};
  const s = app.service;
  if (!s) return null;
  const usual = parish.cover_layout ?? "above";
  const was = { layout: s.cover_layout ?? usual, size: s.cover_size ?? "medium", caption: s.cover_caption ?? "", above: s.cover_above ?? "", image: s.cover_image ?? null };
  let image = was.image;

  const thumb = el("img.cover-thumb", { alt: "" });
  const name = el("span.muted.small.back-file");
  const reset = el("button", { onclick: () => ((image = null), show(), onchange()), title: "Use the parish logo on the cover again" }, "✕ Parish logo");
  const choose = el(
    "button",
    {
      title: "Choose a picture for this service's cover, in place of the parish logo",
      onclick: async () => {
        // From the media library's #CoverArt.
        const path = await pickMedia({ kind: "image", tag: "CoverArt", exts: ["png", "jpg", "jpeg"], otherFile: false, title: "Choose a picture for this service's cover" });
        if (path) ((image = path), show(), onchange());
      },
    },
    "Choose…",
  );
  const layout = el("select", { onchange: () => (show(), onchange()) }, COVER_LAYOUTS.map(([v, l]) => el("option", { value: v, selected: v === was.layout }, v === usual ? `${l} (the parish's usual)` : l)));
  const size = el("select", { onchange: () => onchange() }, [["small", "Small"], ["medium", "Medium"], ["large", "Large"]].map(([v, l]) => el("option", { value: v, selected: v === was.size }, l)));
  const caption = el("textarea", { rows: 2, onchange: () => onchange(), value: was.caption, placeholder: "e.g. May angels lead you into paradise." });
  const above = el("textarea", { rows: 2, onchange: () => onchange(), value: was.above, placeholder: "e.g. The Cathedral of St. James" });
  const field = (label, control) => el("label.field", {}, el("span", {}, label), control);
  const sizeField = field("Picture size", size);
  const captionField = field("Caption under the picture (leave empty for none)", caption);

  const show = () => {
    const file = image ?? parish.logo;
    thumb.hidden = !file;
    if (file) thumb.src = assetUrl(null, file);
    name.textContent = image ? image.split(/[\\/]/).pop() : file ? "The parish logo" : "No picture: the parish has no logo yet";
    reset.hidden = !image;
    // Only one of the title pages sizes; no picture has no caption.
    sizeField.hidden = layout.value !== "title_page_top";
    captionField.hidden = !file;
  };
  show();

  return {
    /** Whether these fields still show what the service and parish have. */
    current: (s, p) =>
      (p.logo ?? null) === (parish.logo ?? null) &&
      (p.cover_layout ?? "above") === usual &&
      was.layout === (s.cover_layout ?? usual) &&
      was.size === (s.cover_size ?? "medium") &&
      was.caption === (s.cover_caption ?? "") &&
      was.above === (s.cover_above ?? "") &&
      was.image === (s.cover_image ?? null),
    nodes: [
      el("div.field", {}, el("span", {}, "Header image (PNG or JPEG)"), el("div.parish-logo-row", {}, thumb, name, choose, reset)),
      field("Where it goes", layout),
      sizeField,
      field("Text above the picture (leave empty for none)", above),
      captionField,
    ],
    save: async () => {
      // Only what changed (call says why one is refused).
      const ok = async (done) => (await done) !== undefined;
      if (image !== was.image && !(await ok(image ? call("set_service_cover_image", { path: image }) : call("clear_service_cover_image")))) return false;
      if (layout.value !== was.layout && !(await ok(call("set_service_cover", { layout: layout.value === usual ? null : layout.value })))) return false;
      if (size.value !== was.size && !(await ok(call("set_service_cover_size", { size: size.value === "medium" ? null : size.value })))) return false;
      if (caption.value !== was.caption && !(await ok(call("set_service_cover_caption", { caption: caption.value.trim() || null })))) return false;
      if (above.value !== was.above && !(await ok(call("bulletin_set_cover_line", { line: "above", text: above.value })))) return false;
      Object.assign(was, { image, layout: layout.value, size: size.value, caption: caption.value.trim(), above: above.value.trim() });
      return true;
    },
  };
}
