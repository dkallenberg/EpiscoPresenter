// ⚙ Settings → Sanctuary camera…: which video device on this computer the
// sanctuary screen shows (the video switcher's USB webcam output, a USB HDMI
// capture device, any webcam), with a preview. And the Camera button's
// warning when the sanctuary window cannot get a picture from it.
//
// The choice belongs to this computer, so it is kept here (localStorage),
// not in the service. The sanctuary window runs the camera (/js/camera.js).

import { allowCameraWhere, cameraStatus, chooseCamera, chosenCamera, listCameras, openCamera, watchCameraStatus } from "/js/camera.js";
import { app, el, helpLink } from "/js/control/util.js";

const PROBLEM = {
  missing: "The sanctuary camera is not connected",
  denied: "EpiscoPresenter may not use the camera",
  unsupported: "This computer cannot show a camera",
};

/** The Camera button: a warning while the sanctuary screen has no picture. */
function showStatus() {
  const b = document.getElementById("btn-camera");
  if (!b) return;
  const s = cameraStatus();
  const chosen = chosenCamera();
  const problem = chosen && s.state in PROBLEM ? PROBLEM[s.state] : null;
  b.classList.toggle("camera-warn", Boolean(problem));
  b.classList.toggle("camera-unset", !chosen);
  b.textContent = problem ? "Camera ⚠" : "Camera";
  b.title = !chosen
    ? "No camera is chosen for the sanctuary yet: ⚙ Settings → Sanctuary camera…"
    : problem
      ? `${problem}: ${s.message || chosen}. The slide stays up until it is back. ⚙ Settings → Sanctuary camera… (C)`
      : `${chosen} full screen on the sanctuary; the live stream carries on. It stays up across slides until you turn it off (C)`;
}

export function initCameraButton() {
  showStatus();
  watchCameraStatus(showStatus);
}

export async function openCameraSettings() {
  if (app.mode === "planner") return;
  let preview = null;
  const video = el("video.camera-preview", { muted: true, autoplay: true, playsInline: true });
  video.muted = true;
  const note = el("p.small.muted");
  const select = el("select");
  const stopPreview = () => {
    preview?.getTracks().forEach((t) => t.stop());
    preview = null;
    video.srcObject = null;
  };
  const close = () => {
    stopPreview();
    overlay.remove();
  };
  const showPreview = async () => {
    stopPreview();
    const label = select.value;
    if (!label) {
      note.textContent = "No camera: the Camera button leaves the slide up, and a Live camera item shows black.";
      return;
    }
    note.textContent = "Opening the camera…";
    try {
      preview = await openCamera(label);
      video.srcObject = preview;
      video.play().catch(() => {});
      const s = preview.getVideoTracks()[0]?.getSettings?.() ?? {};
      note.textContent = s.width ? `Picture: ${s.width}×${s.height}${s.frameRate ? `, ${Math.round(s.frameRate)} frames a second` : ""}.` : "";
    } catch (e) {
      note.textContent = e.message;
    }
  };

  const fill = async () => {
    note.textContent = "Looking for cameras…";
    let cams = [];
    try {
      cams = await listCameras();
    } catch (e) {
      note.textContent =
        e?.name === "NotAllowedError"
          ? `EpiscoPresenter may not use the camera. Allow it in ${allowCameraWhere()}, then open this window again. On Windows, if a box asked whether this app may use the camera, choose Allow.`
          : e?.name === "NotFoundError"
            ? "No camera is connected to this computer. Plug in the video switcher's USB cable (or a capture device) and press Look again."
            : e.message;
    }
    const chosen = chosenCamera();
    const names = [...new Set(cams.map((c) => c.label))];
    // A chosen camera that is unplugged now stays in the list.
    if (chosen && !names.includes(chosen)) names.push(chosen);
    select.replaceChildren(
      el("option", { value: "" }, "None"),
      ...names.map((n) => el("option", { value: n, selected: n === chosen }, cams.some((c) => c.label === n) ? n : `${n} (not connected)`)),
    );
    if (!chosen && names.length === 1) select.value = names[0];
    if (cams.length || chosen) await showPreview();
  };
  select.addEventListener("change", showPreview);

  const status = cameraStatus();
  const overlay = el(
    "div.modal-overlay",
    { onmousedown: (e) => e.target === overlay && close() },
    el(
      "div.modal.camera-modal",
      {},
      el("h3", {}, "Sanctuary camera", helpLink("Live-Camera")),
      el(
        "p.small",
        {},
        "The camera the sanctuary screen shows: the video switcher's USB output (an ATEM shows up as a webcam, with the stream's words already on it), a USB HDMI capture device or any webcam on this computer. The Camera button (key C) puts it full screen on the sanctuary in place of the slide until it is pressed again; the look ",
        el("em", {}, "Live camera: what the stream shows"),
        " does it for a planned item. The live stream is not changed.",
      ),
      el("div.camera-row", {}, el("label.field", {}, el("span", {}, "Camera"), select), el("button.small", { onclick: fill }, "Look again")),
      video,
      note,
      chosenCamera() && status.state !== "live" && status.state !== "closed" && status.message
        ? el("p.warn-note", {}, `Sanctuary screen: ${status.message}`)
        : null,
      el("p.muted.small", {}, "Chosen for this computer only. No sound is taken from the camera."),
      el(
        "div.modal-actions",
        {},
        el("button", { onclick: close }, "Cancel"),
        el(
          "button.primary",
          {
            onclick: () => {
              chooseCamera(select.value);
              showStatus();
              close();
            },
          },
          "Save",
        ),
      ),
    ),
  );
  document.body.append(overlay);
  await fill();
}
