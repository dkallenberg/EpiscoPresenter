// Right pane: live output previews, now / next, transport, quick actions and
// the stage message box.

import { activeSlide, send } from "/js/bridge.js";
import { mountStage, renderSanctuary, renderStream } from "/js/render.js";
import { onCameraChange, runCamera } from "/js/camera.js";
import { app, el, nextPosition, slideCount, slideSummary } from "/js/control/util.js";

export function initStage() {
  const sanctuary = mountStage(document.getElementById("preview-sanctuary"));
  const stream = mountStage(document.getElementById("preview-stream"));

  document.querySelectorAll("[data-cmd]").forEach((b) =>
    b.addEventListener("click", () => send({ type: b.dataset.cmd }).catch(console.error)),
  );
  document.getElementById("blackout-lock")?.addEventListener("click", () =>
    send({ type: "lock_blackout", on: !app.state.blackout_locked }).catch(console.error),
  );

  initPreviewSize();
  initStageBox();

  const form = document.getElementById("stage-form");
  const input = document.getElementById("stage-text");
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    if (!input.value.trim()) return;
    send({ type: "stage_message", text: input.value });
    input.value = "";
  });
  document.querySelectorAll("[data-stage-preset]").forEach((b) =>
    b.addEventListener("click", () => send({ type: "stage_message", text: b.dataset.stagePreset })),
  );

  app.on((what) => {
    // The live-stream computer is only known once the link is.
    applyPreviewSize();
    if (what === "link" || what === "selection") return;
    // EpiscoBulletin has no output previews.
    if (app.mode === "planner") return;
    const active = activeSlide(app.snap);
    renderSanctuary(sanctuary, app.snap, active, { cameraPreview: true });
    renderStream(stream, app.snap, active);
    renderNowNext(active);
    renderArmed();
  });
}

/** The Sanctuary preview shows the live camera itself (a small copy, run
 *  here once a camera is chosen in ⚙ Settings → Sanctuary camera…).
 *  EpiscoPresenter only: the planner has no previews. */
export function initCameraPreview() {
  const sanctuary = document.querySelector("#preview-sanctuary .stage");
  if (!sanctuary) return;
  const wanted = () => {
    const snap = app.snap;
    if (!snap) return false;
    if (snap.state?.camera) return true;
    const a = activeSlide(snap);
    return (a?.slide?.sanctuary ?? a?.cue?.sanctuary)?.background === "camera";
  };
  onCameraChange(() => {
    if (wanted()) renderSanctuary(sanctuary, app.snap, activeSlide(app.snap), { cameraPreview: true });
  });
  runCamera({ preview: true });
}

// ---------- which preview is large ----------
// One large and the other small (click it to swap), or both large. The
// choice is kept on this computer; until one is made, the live-stream
// computer shows its own screen large and every other computer the sanctuary.

const PV_KEY = "presenter.previewMain";
const storedPreview = () => {
  try {
    const v = localStorage.getItem(PV_KEY);
    return ["sanctuary", "stream", "both"].includes(v) ? v : null;
  } catch (e) {
    return null;
  }
};

function applyPreviewSize() {
  const main = storedPreview() ?? (app.snap?.link?.role === "slave" ? "stream" : "sanctuary");
  const host = document.getElementById("previews");
  host.dataset.main = main;
  host.querySelectorAll(".pv").forEach((pv) => {
    const big = main === "both" || pv.dataset.output === main;
    pv.classList.toggle("main", big);
    pv.title = big ? "" : `Show the ${pv.dataset.output === "stream" ? "live stream" : "sanctuary"} large`;
  });
  document.querySelectorAll("#pv-size [data-pv]").forEach((b) => b.classList.toggle("active", b.dataset.pv === main));
}

function setPreviewSize(main) {
  try {
    localStorage.setItem(PV_KEY, main);
  } catch (e) {}
  applyPreviewSize();
}

function initPreviewSize() {
  document.querySelectorAll("#pv-size [data-pv]").forEach((b) => b.addEventListener("click", () => setPreviewSize(b.dataset.pv)));
  document.querySelectorAll("#previews .pv").forEach((pv) =>
    pv.addEventListener("click", () => {
      if (!pv.classList.contains("main")) setPreviewSize(pv.dataset.output);
    }),
  );
  applyPreviewSize();
}

// ---------- the stage message box ----------
// Open or closed as the operator left it; an active message shows above it
// either way.
function initStageBox() {
  const box = document.getElementById("stage-box");
  try {
    box.open = localStorage.getItem("presenter.stageOpen") === "1";
  } catch (e) {}
  box.addEventListener("toggle", () => {
    try {
      localStorage.setItem("presenter.stageOpen", box.open ? "1" : "0");
    } catch (e) {}
  });
}

function describe(service, pos) {
  if (!pos) return null;
  const cue = service.cues[pos.cue];
  const slide = cue.content.kind === "liturgy" ? cue.content.slides[pos.slide] : null;
  const n = slideCount(cue);
  // The operator's step at the end of a reading: the words to listen for.
  if (slide?.operator) return { title: cue.title, where: "end of the reading (screens unchanged)", text: `Listen for: ${slide.operator}`, operator: true };
  return { title: cue.title, where: n > 1 ? `slide ${pos.slide + 1} of ${n}` : "", text: slideSummary(slide) };
}

function line(label, info, fallback) {
  return el(
    "div.nn-line",
    {},
    el("span.nn-label", {}, label),
    info
      ? el("span.nn-body", {}, el("strong", {}, info.title), info.where ? ` · ${info.where}` : "", info.text ? el(`div.nn-text${info.operator ? ".nn-operator" : ""}`, {}, info.text) : null)
      : el("span.nn-body.muted", {}, fallback),
  );
}

function renderNowNext(active) {
  const host = document.getElementById("now-next");
  const service = app.service;
  if (!service) return host.replaceChildren();
  const now = active ? describe(service, active.pos) : null;
  const next = describe(service, nextPosition(service, app.state.active));
  host.replaceChildren(
    line("NOW", now, "Before the service · the announcements"),
    line("NEXT", next, "End of service"),
  );
}

function renderArmed() {
  const st = app.state;
  const set = (cmd, on) => document.querySelector(`[data-cmd="${cmd}"]`)?.classList.toggle("armed", Boolean(on));
  set("toggle_blackout", st.blackout);
  set("toggle_camera", st.camera);
  // Locked: the button shows its state but cannot change it.
  const lock = document.getElementById("blackout-lock");
  const blackout = document.querySelector('[data-cmd="toggle_blackout"]');
  if (lock && blackout) {
    lock.textContent = st.blackout_locked ? "🔒" : "🔓";
    lock.classList.toggle("locked", Boolean(st.blackout_locked));
    lock.title = st.blackout_locked ? "Blackout is locked. Click to unlock it." : "Lock Blackout as it is, so it cannot be turned on or off by accident";
    blackout.disabled = Boolean(st.blackout_locked);
    blackout.textContent = st.blackout_locked ? (st.blackout ? "Blackout (locked)" : "Blackout locked off") : "Blackout";
  }
  set("clear_text", st.text_cleared);
  set("clear_media", st.media_cleared);
  set("reset", !st.active);
  const msg = st.stage_message;
  const current = document.getElementById("stage-current");
  current.hidden = !msg;
  current.querySelector(".msg").textContent = msg ?? "";
  // Banner visible on every control screen (both nodes).
  const banner = document.getElementById("stage-banner");
  banner.hidden = !msg;
  banner.textContent = msg ? `Stage: ${msg}` : "";
}
