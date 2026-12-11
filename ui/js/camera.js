// The live camera on the sanctuary screen: a video device on this computer
// (the ATEM's USB webcam output, a USB HDMI capture device, any webcam),
// chosen in ⚙ Settings → Sanctuary camera… and remembered by its name on
// this computer.
//
// The sanctuary window opens the camera once and keeps it running, so it
// appears at once when the operator shows it. One <video> element is reused
// by every redraw. If the device is missing or unplugged it tries again
// every few seconds and whenever a device is plugged in.
//
// The sanctuary window reports how the camera is doing in localStorage
// (`camera.status`), which the control window reads (same app, same origin).
// The control window runs a small copy of the camera for its Sanctuary
// preview (runCamera({ preview: true })), which reports nothing.

const CHOICE = "camera.device";
const STATUS = "camera.status";
const RETRY_MS = 4000;

const store = {
  get: (k) => { try { return localStorage.getItem(k); } catch { return null; } },
  set: (k, v) => { try { v == null ? localStorage.removeItem(k) : localStorage.setItem(k, v); } catch {} },
};

/** The chosen device's name, or null when none is chosen (then the
 *  sanctuary window never opens a camera, and never asks to). */
export const chosenCamera = () => store.get(CHOICE) || null;

export function chooseCamera(label) {
  store.set(CHOICE, label || null);
  // Other windows hear of it through the storage event; this one now.
  if (running) Promise.resolve(opening).then(start);
}

/** Video constraints, no sound: full HD for the screen, small for a preview. */
const FULL = { width: { ideal: 1920 }, height: { ideal: 1080 }, frameRate: { ideal: 60 } };
const SMALL = { width: { ideal: 640 }, height: { ideal: 360 }, frameRate: { ideal: 30 } };
const constraints = (deviceId, size = FULL) => ({
  audio: false,
  video: { ...(deviceId ? { deviceId: { exact: deviceId } } : {}), ...size },
});

const hasMedia = () => Boolean(navigator.mediaDevices?.getUserMedia);

/** Where to allow the camera on this computer's system. */
export const allowCameraWhere = () =>
  /Windows/i.test(navigator.userAgent)
    ? "Settings → Privacy & security → Camera (turn on Camera access and Let desktop apps access your camera)"
    : "System Settings → Privacy & Security → Camera";

/** The video devices, with their names. Names are only given once the app
 *  may use the camera, so this asks first (and stops that test at once). */
export async function listCameras() {
  if (!hasMedia()) throw new Error("This computer's web view cannot use cameras.");
  let devices = await navigator.mediaDevices.enumerateDevices();
  if (!devices.some((d) => d.kind === "videoinput" && d.label)) {
    const test = await navigator.mediaDevices.getUserMedia({ video: true, audio: false });
    test.getTracks().forEach((t) => t.stop());
    devices = await navigator.mediaDevices.enumerateDevices();
  }
  return devices.filter((d) => d.kind === "videoinput").map((d) => ({ id: d.deviceId, label: d.label || "Camera" }));
}

/** Opens the camera with this name (or the default one). Throws a `missing` or
 *  `denied` error the caller can show. */
export async function openCamera(label = chosenCamera(), size = FULL) {
  if (!hasMedia()) throw Object.assign(new Error("This computer's web view cannot use cameras."), { reason: "unsupported" });
  try {
    let id = null;
    if (label) {
      const cams = await listCameras();
      id = cams.find((c) => c.label === label)?.id;
      if (!id) throw Object.assign(new Error(`“${label}” is not connected.`), { reason: "missing" });
    }
    return await navigator.mediaDevices.getUserMedia(constraints(id, size));
  } catch (e) {
    if (e.reason) throw e;
    const denied = e?.name === "NotAllowedError" || e?.name === "SecurityError";
    const reason = denied ? "denied" : "missing";
    const message = denied
      ? `EpiscoPresenter may not use the camera. Allow it in ${allowCameraWhere()}, then open the sanctuary screen again.`
      : e?.name === "NotFoundError" || e?.name === "OverconstrainedError"
        ? "No camera is connected."
        : e?.message || "The camera could not be opened.";
    throw Object.assign(new Error(message), { reason });
  }
}

// ---------- the sanctuary window's running camera ----------

let video = null;
let stream = null;
let state = { state: "off", message: "" };
let retry = null;
let opening = null;
let running = false;
// The sanctuary window reports to the control window; a preview does not.
let reporting = true;
let size = FULL;
const listeners = new Set();

function report(next) {
  state = { ...next, label: chosenCamera(), at: Date.now() };
  if (reporting) store.set(STATUS, JSON.stringify(state));
  for (const cb of listeners) cb(state);
}

function stop() {
  stream?.getTracks().forEach((t) => t.stop());
  stream = null;
  if (video) video.srcObject = null;
}

function scheduleRetry() {
  clearTimeout(retry);
  retry = setTimeout(start, RETRY_MS);
}

async function start() {
  clearTimeout(retry);
  if (!opening) opening = openChosen().finally(() => (opening = null));
  return opening;
}

async function openChosen() {
  stop();
  if (!chosenCamera()) return report({ state: "off", message: "" });
  try {
    stream = await openCamera(chosenCamera(), size);
    const track = stream.getVideoTracks()[0];
    // Unplugged: wait for it to come back.
    track?.addEventListener("ended", () => {
      report({ state: "missing", message: "The camera was disconnected." });
      stop();
      scheduleRetry();
    });
    cameraVideo().srcObject = stream;
    video.play().catch(() => {});
    report({ state: "live", message: track?.label ?? "" });
  } catch (e) {
    report({ state: e.reason ?? "missing", message: e.message });
    // Refused permission does not change by itself: no point asking again.
    if (e.reason !== "denied" && e.reason !== "unsupported") scheduleRetry();
  }
}

/** The one playing <video> of the camera (sanctuary window). */
export function cameraVideo() {
  if (!video) {
    video = document.createElement("video");
    video.className = "bg bg-camera";
    video.muted = true;
    video.autoplay = true;
    video.playsInline = true;
    video.style.objectFit = "cover";
  }
  return video;
}

/** Whether the camera is showing a picture now. */
export const cameraLive = () => state.state === "live";

/** Calls `cb(status)` whenever the camera comes or goes. */
export function onCameraChange(cb) {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

/** Starts the camera in this window and keeps it running: full size in the
 *  sanctuary window, small with `preview` (the control window's Sanctuary
 *  preview). */
export function runCamera({ preview = false } = {}) {
  reporting = !preview;
  size = preview ? SMALL : FULL;
  running = true;
  if (!hasMedia()) return report({ state: chosenCamera() ? "unsupported" : "off", message: "This computer's web view cannot use cameras." });
  start();
  navigator.mediaDevices.addEventListener?.("devicechange", () => {
    if (state.state !== "live") start();
  });
  // A different camera chosen in Settings (the control window).
  window.addEventListener("storage", (e) => {
    if (e.key === CHOICE) Promise.resolve(opening).then(start);
  });
  window.addEventListener("beforeunload", () => {
    stop();
    if (reporting) store.set(STATUS, JSON.stringify({ state: "closed", at: Date.now() }));
  });
}

// ---------- the control window ----------

/** How the sanctuary window's camera is doing: { state, message, label }.
 *  state is "live", "missing", "denied", "unsupported", "closed" or "off". */
export function cameraStatus() {
  try {
    return JSON.parse(store.get(STATUS)) ?? { state: "closed" };
  } catch {
    return { state: "closed" };
  }
}

/** Calls `cb(status)` when the sanctuary window reports a change. */
export function watchCameraStatus(cb) {
  const on = (e) => e.key === STATUS && cb(cameraStatus());
  window.addEventListener("storage", on);
  return () => window.removeEventListener("storage", on);
}
