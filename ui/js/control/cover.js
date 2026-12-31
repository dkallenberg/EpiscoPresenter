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
    ?.append(el("button.small.cover-edit", { onclick: () => openCover(), title: "This service's picture, where it goes, its size and its caption" }, "Edit header image and cover…"));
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
  const was = { layout: s.cover_layout ?? usual, size: s.cover_size ?? "medium", caption: s.cover_caption ?? "", image: s.cover_image ?? null };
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
  const field = (label, control) => el("label.field", {}, el("span", {}, label), control);
  const sizeField = field("Picture size", size);
  const captionField = field("Caption under the picture (leave empty for none)", caption);

  const show = () => {
    const file = image ?? parish.logo;
    thumb.hidden = !file;
    if (file) thumb.src = assetUrl(null, file);
    name.textContent = image ? image.split(/[\\/]/).pop() : file ? "The parish logo" : "No picture: the parish has no logo yet";
    reset.hidden = !image;
    // Only the title pages have a caption, and only one of them sizes.
    sizeField.hidden = layout.value !== "title_page_top";
    captionField.hidden = !layout.value.startsWith("title_page");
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
      was.image === (s.cover_image ?? null),
    nodes: [
      el("div.field", {}, el("span", {}, "Header image (PNG or JPEG)"), el("div.parish-logo-row", {}, thumb, name, choose, reset)),
      field("Where it goes", layout),
      sizeField,
      captionField,
    ],
    save: async () => {
      // Only what changed (call says why one is refused).
      const ok = async (done) => (await done) !== undefined;
      if (image !== was.image && !(await ok(image ? call("set_service_cover_image", { path: image }) : call("clear_service_cover_image")))) return false;
      if (layout.value !== was.layout && !(await ok(call("set_service_cover", { layout: layout.value === usual ? null : layout.value })))) return false;
      if (size.value !== was.size && !(await ok(call("set_service_cover_size", { size: size.value === "medium" ? null : size.value })))) return false;
      if (caption.value !== was.caption && !(await ok(call("set_service_cover_caption", { caption: caption.value.trim() || null })))) return false;
      Object.assign(was, { image, layout: layout.value, size: size.value, caption: caption.value.trim() });
      return true;
    },
  };
}
