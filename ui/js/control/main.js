// Operator control window: boot, top bar, tabs and keyboard shortcuts.

import { doneLibraryItem, isLibraryEdit, saveLibraryItem } from "/js/control/libedit.js";
import { connectStore, inTauri, invoke, listen, send, setPlannerMode } from "/js/bridge.js";
import { initBulletin, openParish } from "/js/control/bulletin.js";
import { initStorage, openLibrarySettings } from "/js/control/storage.js";
import { driveNote, initDriveUpload } from "/js/control/driveupload.js";
import { initEditor } from "/js/control/editor.js";
import { initHandoff, initHome, showHome } from "/js/control/home.js";
import { initInUse, viewOnly } from "/js/control/inuse.js";
import { initUndo } from "/js/control/undo.js";
import { initUpdates, openUpdates } from "/js/control/update.js";
import { initSplash } from "/js/control/splash.js";
import { openLayouts } from "/js/control/layouts.js";
import { openBackgroundSets } from "/js/control/bgsets.js";
import { onArtworkChange } from "/js/backgrounds.js";
import { fontsReady } from "/js/render.js";
import { initOutputs } from "/js/control/outputs.js";
import { initCameraButton, openCameraSettings } from "/js/control/camera.js";
import { deckError, load as loadDeck, onDeckChange, pageCount } from "/js/deckpdf.js";
import { initLibrary } from "/js/control/library.js";
import { openServiceSettings } from "/js/control/looks.js";
import { initSlides } from "/js/control/slides.js";
import { initCameraPreview, initStage } from "/js/control/stage.js";
import { initTimeline } from "/js/control/timeline.js";
import { app, call, friendly, openHelp, reportWarnings, toast } from "/js/control/util.js";
import { openConnection } from "/js/control/connection.js";
import { openRemote } from "/js/control/remote.js";
import { initStatus, renderStatus } from "/js/control/status.js";

const $ = (id) => document.getElementById(id);

// ---------- tabs ----------
// EpiscoPlanner's bulletin, script and website bulletin share one tab,
// Documents, with a switch beside the tabs for which one; it opens on the
// one shown last.
const DOCS = ["bulletin", "script", "web"];
const lastDoc = () => {
  try {
    const v = localStorage.getItem("planner.docView");
    return DOCS.includes(v) ? v : "bulletin";
  } catch (e) {
    return "bulletin";
  }
};
document.body.classList.add("slides-tab");
document.querySelectorAll(".tabs button[data-tab]").forEach((b) =>
  b.addEventListener("click", () => {
    document.querySelectorAll(".tabs button[data-tab], .tab").forEach((x) => x.classList.remove("active"));
    b.classList.add("active");
    $(`tab-${b.dataset.tab}`).classList.add("active");
    document.body.classList.toggle("slides-tab", b.dataset.tab === "slides");
    const doc = DOCS.includes(b.dataset.tab);
    document.body.classList.toggle("docs-tab", doc);
    $("btn-docs").classList.toggle("active", doc);
    if (doc) {
      try {
        localStorage.setItem("planner.docView", b.dataset.tab);
      } catch (e) {}
    }
  }),
);
$("btn-docs").addEventListener("click", () => document.querySelector(`.tabs button[data-tab="${lastDoc()}"]`)?.click());

// EpiscoPlanner: day and night colours (the presenter is always dark).
{
  const btn = document.getElementById("btn-theme");
  const show = () => {
    const day = document.body.classList.contains("day");
    btn.textContent = day ? "☾ Night colours" : "☀ Day colours";
    btn.title = day ? "Switch to night colours" : "Switch to day colours";
  };
  btn?.addEventListener("click", () => {
    const day = document.body.classList.toggle("day");
    try {
      localStorage.setItem("planner.theme", day ? "day" : "night");
    } catch (e) {}
    show();
  });
  if (btn) show();
}

// EpiscoPlanner opens on the bulletin straight away (it says so before the
// page loads; see run_planner).
if (window.__EPISCO_MODE__ === "planner") $("btn-docs").click();

// ---------- file actions ----------
const hasUnsaved = () => app.service && (app.service.modified || app.service.cues.some((c) => c.modified));
let saveError = null;

$("btn-services").addEventListener("click", () => showHome());
$("lib-edit-save").addEventListener("click", () => saveLibraryItem());
$("btn-updates").addEventListener("click", () => openUpdates());
$("lib-edit-done").addEventListener("click", () => doneLibraryItem());
$("btn-save").addEventListener("click", () => saveService(true));
$("save-status").addEventListener("click", async () => {
  // A service with no file (the example) can be kept as a scheduled service.
  if (app.service && !app.service.plan_path) {
    const today = new Date().toISOString().slice(0, 10);
    const path = await call("service_keep", { date: app.service.date ?? today });
    if (path) toast("Kept. This service now saves automatically.");
  } else if (saveError) {
    toast(friendly(saveError), "error");
  }
});
$("drive-status").addEventListener("click", () => openLibrarySettings(false));
listen("episco://autosave", (s) => {
  saveError = s.ok ? null : s.error;
  renderTopbar();
});
$("btn-settings").addEventListener("click", () => openServiceSettings());
$("btn-layouts").addEventListener("click", openLayouts);
$("btn-bgsets").addEventListener("click", () => openBackgroundSets());
// The parish's background sets changed: the previews draw again.
onArtworkChange(() => app.service && app.emit("service"));
// The stream's font has loaded: the previews draw again, fitted to it.
fontsReady.then(() => app.service && app.emit("service"));
$("btn-connection").addEventListener("click", () => openConnection());
$("btn-remote").addEventListener("click", () => openRemote());
$("btn-camera-settings").addEventListener("click", () => openCameraSettings());
$("btn-parish").addEventListener("click", () => openParish());
$("btn-help").addEventListener("click", () => openHelp());
// F1, or ⌘? on the Mac (Ctrl+? elsewhere): the user guide.
document.addEventListener("keydown", (e) => {
  if (e.key === "F1" || ((e.metaKey || e.ctrlKey) && e.key === "?")) {
    e.preventDefault();
    openHelp();
  }
});
initOutputs();
initCameraButton();

// ⚙ Settings: one menu for everything not used every week. Choosing an
// entry closes it (the day/night switch leaves it open to see the change).
{
  const menu = $("settings-menu");
  const close = () => (menu.hidden = true);
  $("btn-menu").addEventListener("click", (e) => {
    e.stopPropagation();
    menu.hidden = !menu.hidden;
  });
  menu.addEventListener("click", (e) => {
    if (e.target.closest("button") && e.target.closest("button").id !== "btn-theme") close();
    else e.stopPropagation();
  });
  document.addEventListener("click", close);
  document.addEventListener("keydown", (e) => e.key === "Escape" && close());
}

// The announcements deck (and Google Slides pages in made slides): shown at
// once from this computer's copy, then downloaded again once per run, so
// both computers show the deck as it is now (an old copy numbers its slides
// differently). The slide count is recorded so a single pass steps through
// every slide; the stream computer downloads again when the sanctuary
// computer counts a different number.
let deckUrl = null;
const refreshed = new Set();
const refreshDeck = (url) => {
  if (refreshed.has(url)) return;
  refreshed.add(url);
  invoke("deck_fetch", { url, refresh: true }).catch(() => {});
};
const syncDeckCount = (url) => {
  const n = pageCount(url);
  const s = app.service;
  if (!n || !s || s.announcements_deck !== url || s.deck_slides === n) return;
  if (!app.readonly) call("deck_set_slides", { slides: n });
  else if (s.deck_slides && !refreshed.has(`${url}#${s.deck_slides}`)) {
    refreshed.add(`${url}#${s.deck_slides}`);
    invoke("deck_fetch", { url, refresh: true }).catch(() => {});
  }
};
const madeDecks = (service) => {
  const urls = new Set();
  for (const cue of service?.cues ?? []) {
    if (cue.content.kind !== "liturgy") continue;
    for (const slide of cue.content.slides ?? []) {
      for (const b of slide.blocks ?? []) {
        const m = /^deck:(.*)#page=\d+$/.exec(b.src ?? "");
        if (m) urls.add(m[1]);
      }
    }
  }
  return urls;
};
app.on((what) => {
  if (what !== "service") return;
  const url = app.service?.announcements_deck ?? null;
  if (url && url !== deckUrl)
    loadDeck(url, true).then((pages) => {
      // Say why, so it can be put right (deckpdf.js).
      if (!pages && deckError(url)) toast(`The announcements' slides can't be shown on this computer: ${deckError(url)}`, "warn");
      syncDeckCount(url);
      refreshDeck(url);
    });
  deckUrl = url;
  madeDecks(app.service).forEach(refreshDeck);
  if (url) syncDeckCount(url);
});
onDeckChange(syncDeckCount);
document.addEventListener("keydown", (e) => {
  // ⌘S saves the selected item (editor.js); ⌥⌘S saves the whole service.
  if ((e.metaKey || e.ctrlKey) && e.altKey && e.key.toLowerCase() === "s") {
    e.preventDefault();
    e.stopImmediatePropagation();
    saveService(e.shiftKey);
  }
}, true);

async function saveService(saveAs) {
  const path = await call("save_service", { saveAs });
  if (path) toast(saveAs ? `Saved a copy to ${path}` : "Saved");
}

// ---------- presentation shortcuts ----------
document.addEventListener("keydown", (e) => {
  if (e.target.closest("textarea, input, select, [contenteditable='true']") || e.metaKey || e.ctrlKey) return;
  // Never drive the screens while a dialog or picker is open: stray typing
  // there would otherwise advance slides or black out the outputs.
  if (document.querySelector(".modal-overlay, .bg-picker, .layout-tool, .outputs-panel")) return;
  const cmd = {
    ArrowRight: "next",
    ArrowDown: "next",
    PageDown: "next",
    " ": "next",
    ArrowLeft: "prev",
    ArrowUp: "prev",
    PageUp: "prev",
    b: "toggle_blackout",
    c: "toggle_camera",
    Escape: "clear_text",
    m: "clear_media",
  }[e.key];
  if (!cmd) return;
  e.preventDefault();
  send({ type: cmd }).catch(console.error);
});

// ---------- top bar ----------
function renderTopbar() {
  const s = app.service;
  const isTemplate = /[\\/]templates[\\/][^\\/]+[\\/]service\.toml$/.test(s?.plan_path ?? "");
  // A Library item being edited on its own (libedit.js).
  const libEdit = isLibraryEdit(s);
  $("service-title").textContent = s ? `${isTemplate ? "Template: " : libEdit ? "Library: " : ""}${s.title || "Untitled service"}` : "";
  $("service-when").textContent = s && !isTemplate && !libEdit ? when(s.date, s.time) : "";
  $("lib-edit-bar").hidden = !libEdit;
  document.body.classList.toggle("library-edit", libEdit);
  const status = $("save-status");
  status.hidden = !s || app.readonly || libEdit;
  if (s) {
    const [text, cls, title] = !s.plan_path
      ? ["Not saved yet · Keep this service", "warn", "This service has no file yet (an example or a copy). Click to keep it with your services; from then on it saves by itself."]
      : saveError
        ? ["⚠ Could not save · Details", "error", `${friendly(saveError)}\nClick for details.`]
        : hasUnsaved()
          ? ["Saving…", "pending", "Changes save by themselves a moment after you stop editing."]
          : ["Saved ✓", "ok", `Saved by itself to ${s.plan_path}`];
    status.textContent = text;
    status.className = `save-status ${cls}`;
    status.title = title;
  }
  // EpiscoPlanner with the library in Google Drive: whether it is uploaded.
  const drive = $("drive-status");
  const note = s && s.plan_path && !app.readonly && app.mode === "planner" ? driveNote(hasUnsaved()) : null;
  drive.hidden = !note;
  if (note) {
    const [text, cls, title] = note;
    drive.textContent = text;
    drive.className = `save-status ${cls}`;
    drive.title = title;
  }
  // View only because it is open elsewhere still leaves the other services.
  $("btn-services").disabled = app.snap.link?.role === "slave";
  $("btn-settings").disabled = app.readonly || !s || libEdit;
  $("btn-save").disabled = app.readonly || !s;

  renderStatus();
}

/** "Sun 15 Nov · 10:30 am" from a service's date and time. */
export function when(date, time) {
  const parts = [];
  if (date) {
    const [y, m, d] = date.split("-").map(Number);
    const day = new Date(y, m - 1, d);
    parts.push(day.toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short" }));
  }
  if (time) {
    const [h, min] = time.split(":").map(Number);
    parts.push(`${((h + 11) % 12) + 1}:${String(min).padStart(2, "0")} ${h < 12 ? "am" : "pm"}`);
  }
  return parts.join(" · ");
}

// ---------- boot ----------
initStatus();
initTimeline();
initSlides();
initEditor();
initLibrary();
initHome();
initStage();
initBulletin();
app.on(renderTopbar);

if (!inTauri) {
  initSplash();
  $("link").querySelector(".status-text").textContent = "Open this page inside the EpiscoPresenter app";
} else {
  // EpiscoPlanner: the same window without the output screens and live controls.
  // The planner announces itself before the page loads; ask only otherwise.
  app.mode = window.__EPISCO_MODE__ ?? (await invoke("app_mode").catch(() => "presenter")) ?? "presenter";
  if (app.mode === "planner") {
    document.body.classList.add("planner");
    setPlannerMode(true);
    document.querySelector(".brand").textContent = "EpiscoPlanner";
    document.title = "EpiscoPlanner";
    // The planner opens on its documents; the slides are a tab away.
    $("btn-docs").click();
  }
  if (app.mode !== "planner") initCameraPreview();
  initStorage();
  initDriveUpload(() => renderTopbar());
  initHandoff();
  initInUse();
  initUndo();
  initUpdates();
  initSplash();
  app.vocab = await invoke("vocabulary");
  let last = { service: undefined, state: undefined, link: undefined };
  connectStore((snap) => {
    app.snap = snap;
    app.readonly = snap.link?.role === "slave" || viewOnly();
    document.body.classList.toggle("readonly", app.readonly);
    // Keep a valid selection: default to the on-air cue, else the first.
    const cues = snap.service?.cues ?? [];
    if (!cues.some((c) => c.id === app.selectedId)) {
      app.selectedId = cues[snap.state.active?.cue ?? 0]?.id ?? null;
    }
    const what = snap.service !== last.service ? "service" : snap.state !== last.state ? "state" : "link";
    last = { service: snap.service, state: snap.state, link: snap.link };
    app.emit(what);
  });
}
