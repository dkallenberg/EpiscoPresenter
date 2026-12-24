// The start-up splash (splash.rs): shown while the parish library is
// brought up to date, with one line naming the file being downloaded. Then
// the app looks for a new version (full releases, or betas too, as this
// computer is set); if there is one, it asks whether to upgrade now
// (update.js).
//
// It stays up for at least MIN_SHOWN_MS, so a quick start-up doesn't flash it
// past. After a few seconds Continue lets someone start working; the library goes
// on updating behind the window, and the new version is still offered when
// the check is done.

import { inTauri, invoke, listen } from "/js/bridge.js";
import { offerUpgrade } from "/js/control/update.js";

/** The least time the splash is shown, counted from the page's opening. */
const MIN_SHOWN_MS = 3000;

/** How long before Continue appears (most start-ups are done by then). */
const CONTINUE_AFTER_MS = 4000;

let finished = false;

function hide() {
  const root = document.getElementById("splash");
  if (!root || root.classList.contains("leaving")) return;
  root.classList.add("leaving");
  setTimeout(() => root.remove(), 350);
}

function render(s) {
  if (!s) return;
  const step = document.getElementById("splash-step");
  const file = document.getElementById("splash-file");
  if (step && s.step) step.textContent = s.step;
  // Keep the line's height when there is no file, so nothing jumps.
  if (file) file.textContent = s.file ? `↓ ${s.file}` : "\u00a0";
  if (s.done && !finished) {
    finished = true;
    setTimeout(() => {
      hide();
      if (s.update) offerUpgrade(s.update);
    }, Math.max(0, MIN_SHOWN_MS - performance.now()));
  }
}

export async function initSplash() {
  if (!inTauri) {
    document.getElementById("splash")?.remove();
    return;
  }
  const button = document.getElementById("splash-continue");
  button?.addEventListener("click", hide);
  setTimeout(() => button && (button.hidden = false), CONTINUE_AFTER_MS);
  listen("episco://splash", render);
  // Anything that happened before the window was listening.
  render(await invoke("splash_status").catch(() => ({ done: true })));
}
