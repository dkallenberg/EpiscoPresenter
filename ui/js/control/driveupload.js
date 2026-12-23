// Whether what is saved here has reached Google Drive (a parish library in
// Google Drive reached by the app, drive.rs): the top bar's "Uploaded to
// Drive" note, and the question when closing before an upload to Google
// Drive or GitHub (github.rs) is done (closing.rs).

import { invoke, listen } from "/js/bridge.js";
import { el } from "/js/control/util.js";

let status = null; // drive_status, while the library is a Google Drive folder
let changed = () => {};

async function load() {
  status = await invoke("drive_status").catch(() => null);
  if (!status?.folder) status = null;
  changed();
}

/**
 * The top bar's note: [text, class, tooltip], or null when the library is
 * not a Google Drive folder reached by the app. `saving`: the open service
 * has changes not saved yet.
 */
export function driveNote(saving) {
  const d = status;
  if (!d) return null;
  if (!d.account) return ["⚠ Not uploaded to Drive", "error", "Not signed in to Google on this computer, so changes stay here. Click to sign in."];
  if (d.error) return ["⚠ Not uploaded to Drive", "error", `Google Drive: ${d.error}\nChanges stay on this computer until it can be reached; they upload by themselves then. Click for the library settings.`];
  if (!d.ready) return ["Copying from Drive…", "pending", "Making this computer's copy of the parish folder in Google Drive."];
  if (saving || d.busy || d.dirty || d.last?.unsent > 0) {
    return ["Uploading to Drive…", "pending", "Saved on this computer; on its way to Google Drive. Leave EpiscoBulletin open until it says Uploaded."];
  }
  const at = d.at ? ` (checked ${new Date(d.at * 1000).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })})` : "";
  return ["Uploaded to Drive ✓", "ok", `Everything saved here is in Google Drive${at}. The other computers get it from there.`];
}

// ---------- closing before the upload is done ----------

let dialog = null; // the open question, if any

const appName = () => (window.__EPISCO_MODE__ === "planner" ? "EpiscoBulletin" : "EpiscoPresenter");
const words = (n) => (n === 1 ? "1 change" : `${n} changes`);

function ask(pending) {
  if (dialog) return dialog.update(pending);
  let waiting = false;
  let to = pending?.to || "Google Drive"; // where the changes go
  let timer = null;
  let off = null;
  const title = el("h3");
  const text = el("p");
  const note = el("p.muted.small", { style: { whiteSpace: "pre-line" } });
  const waitBtn = el("button.primary", { onclick: () => wait() }, "Close when uploaded");
  const done = () => {
    clearInterval(timer);
    off?.();
    overlay.remove();
    dialog = null;
  };
  const close = () => {
    done();
    invoke("app_close");
  };
  const update = (p) => {
    if (waiting && p && p.unsent === 0 && !p.busy) return close();
    if (p?.to) to = p.to;
    const n = Math.max(p?.unsent ?? 0, 1);
    title.textContent = `Still uploading to ${to}`;
    text.textContent = waiting
      ? `Uploading to ${to}… ${words(n)} still to go. ${appName()} closes by itself when it is done.`
      : `${words(n)} saved on this computer ${n === 1 ? "has" : "have"} not reached ${to} yet. If you close now, the other computers won't get ${n === 1 ? "it" : "them"} until ${appName()} is opened here again.`;
    note.textContent = p?.error ? `${to} can't be reached right now: ${p.error}` : (p?.notes ?? []).join("\n");
    note.hidden = !note.textContent;
    waitBtn.disabled = waiting;
    waitBtn.textContent = waiting ? "Waiting…" : "Close when uploaded";
  };
  const check = async () => update(await invoke("close_pending").catch(() => null));
  const wait = () => {
    waiting = true;
    update(null);
    check();
    timer = setInterval(check, 2000);
  };
  const overlay = el(
    "div.modal-overlay",
    {},
    el(
      "div.modal",
      {},
      title,
      text,
      note,
      el(
        "div.modal-actions",
        {},
        el("button", { onclick: done }, "Keep open"),
        el("button", { onclick: close }, "Close anyway"),
        waitBtn,
      ),
    ),
  );
  const offs = [];
  for (const ev of ["episco://drive", "episco://github"]) listen(ev, () => waiting && check()).then((f) => offs.push(f));
  off = () => offs.forEach((f) => f());
  document.body.append(overlay);
  waitBtn.focus();
  dialog = { update };
  update(pending);
}

/** `onChange` runs when the Drive status changes (to redraw the top bar). */
export function initDriveUpload(onChange) {
  changed = onChange;
  listen("episco://drive", load);
  listen("episco://storage", load);
  listen("episco://close-pending", (p) => ask(p));
  load();
}
