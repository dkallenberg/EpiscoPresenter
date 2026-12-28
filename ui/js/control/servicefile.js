// A service saved as one file, and opened from one (src-tauri/src/package.rs).
import { call, el, toast } from "/js/control/util.js";
import { fileName, list } from "/js/control/ready.js";

const MB = 1e6;
/** From this size, a file is worth a word before it is saved. */
const LARGE = 500 * MB;
/** The most a stick formatted as FAT32 can hold in one file. */
const FAT32 = 2 ** 32;

/** 1400000000 → "1.4 GB" */
export function sizeWords(bytes) {
  if (bytes >= 1000 * MB) return `${(bytes / (1000 * MB)).toFixed(1)} GB`;
  return bytes >= MB ? `${Math.round(bytes / MB)} MB` : "less than 1 MB";
}

/** What to ask before a service is saved as a file, or null. */
export function saveWords(title, check) {
  const files = check?.files ?? [];
  const parts = [
    list("Not found:", files.filter((f) => f.problem === "missing")),
    list("Not in the parish library, so they can't be put in:", files.filter((f) => f.problem !== "missing")),
    check?.deck_missing ? "Its Google Slides have not been downloaded to this computer. Open the service here once while online to include them." : null,
    check?.size >= LARGE
      ? `The file will be about ${sizeWords(check.size)}, so it may take a few minutes.${check.size >= FAT32 ? " Some USB sticks (FAT32) can't hold a file over 4 GB: use one formatted as exFAT." : ""}`
      : null,
  ].filter(Boolean);
  if (!parts.length) return null;
  const incomplete = files.length || check.deck_missing;
  return [incomplete ? `The file for “${title}” won't have everything in it.` : `Save “${title}” as a file?`, ...parts].join("\n\n");
}

let busy = false;
/** One at a time: a large service takes a while. */
async function alone(work) {
  if (busy) return toast("Still working on the last service file…", "warn");
  busy = true;
  try {
    return await work();
  } finally {
    busy = false;
  }
}

/** Saves a service from the Services screen as one file. */
export const saveServiceFile = (s) =>
  alone(async () => {
    const check = await call("package_check", { path: s.path });
    if (!check) return;
    const message = saveWords(s.title, check);
    if (message && !(await call("confirm", { title: "Save service file", message, okLabel: "Save file…" }))) return;
    if (check.size >= LARGE) toast("Saving starts when you have chosen a place. Leave the stick in until it says it is saved.");
    const saved = await call("package_save", { path: s.path });
    if (saved) toast(`Saved and checked: ${fileName(saved.path)} (${sizeWords(saved.size)})`);
  });

/** "saved by Rector on Sat, Nov 14, 3:05 PM" */
function madeWords(p) {
  const at = p.made_at
    ? new Date(p.made_at * 1000).toLocaleString(undefined, { weekday: "short", month: "short", day: "numeric", hour: "numeric", minute: "2-digit" })
    : "";
  return `saved${p.made_by ? ` by ${p.made_by}` : ""}${at ? ` on ${at}` : ""}`;
}

/** A service of the same name is here, with other contents: which to have?
 *  Resolves to "replace", "keep_both" or null. */
function choose(p) {
  return new Promise((resolve) => {
    const done = (v) => {
      overlay.remove();
      resolve(v);
    };
    const open = p.open != null;
    const overlay = el(
      "div.modal-overlay",
      { onmousedown: (e) => e.target === overlay && done(null) },
      el(
        "div.modal",
        {},
        el("h3", {}, "This service is already here"),
        el("p", {}, `“${p.title}” on this computer is not the same as the one in the file (${madeWords(p)}).`),
        el(
          "p.muted",
          {},
          open
            ? `It is open${p.open ? ` on ${p.open}'s computer` : ""}, so it can't be replaced now.`
            : "Replace deletes the one here. Keep both adds the one in the file as a second service.",
        ),
        el(
          "div.modal-actions",
          {},
          el("button", { onclick: () => done(null) }, "Cancel"),
          el("button.danger-btn", { disabled: open, onclick: () => done("replace") }, "Replace"),
          el("button.primary", { onclick: () => done("keep_both") }, "Keep both"),
        ),
      ),
    );
    document.body.append(overlay);
    overlay.querySelector(".primary").focus();
  });
}

/** Chooses a service file (or plan) and puts it in its place. Resolves to
 *  the plan to open, or null. */
export const openServiceFile = () =>
  alone(async () => {
    const p = await call("package_pick");
    if (!p) return null;
    if (p.kind === "plan") return p.path;
    const place = p.compared === "different" ? await choose(p) : "replace";
    const path = await call("package_install", { place });
    if (path && p.left_out.length) toast(`Not in the file: ${p.left_out.map(fileName).join(", ")}`, "warn");
    return path ?? null;
  });
