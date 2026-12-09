// ⚙ Settings → Tablet remote…: the address (and QR code) a tablet opens to
// step through the service, and the tablets connected now. The page itself
// is served by the sync server (crates/episco-sync/remote/).

import { app, call, el, helpLink } from "/js/control/util.js";

const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;

/** "· 2 tablets" for the link pill, or "". */
export function tabletWords(link) {
  const n = link?.remotes?.length ?? 0;
  return n ? ` · ${plural(n, "tablet", "tablets")}` : "";
}

export async function openRemote() {
  if (app.mode === "planner") return;
  const info = await call("node_info");
  if (!info) return;
  const close = () => {
    app.listeners.delete(redraw);
    overlay.remove();
  };
  const connected = el("div.remote-connected");
  const redraw = () => {
    const names = app.snap?.link?.remotes ?? [];
    connected.replaceChildren(
      names.length
        ? el("p.small", {}, el("strong", {}, "Connected now: "), names.join(", "))
        : el("p.muted.small", {}, "No tablet is connected now."),
    );
  };
  app.on(redraw);
  redraw();

  let body;
  if (info.config.role === "slave") {
    body = el("p", {}, "Tablets connect to the sanctuary computer (the leader). Open this window there for its address.");
  } else if (!info.remote) {
    body = el("p.warn-note", {}, "This computer is not on a network, or the connection could not start: see ⚙ Settings → Connection to the other computer.");
  } else {
    const qr = el("div.remote-qr");
    if (info.remote.qr_svg) qr.innerHTML = info.remote.qr_svg; // SVG made by the app from its own address
    body = el(
      "div.remote-body",
      {},
      qr,
      el(
        "div",
        {},
        el("p", {}, "On a tablet or phone on the same Wi-Fi as this computer, point the camera at the code, or open this address in the browser (Safari, Chrome):"),
        el("p", {}, el("code.remote-url", {}, info.remote.url)),
        el("p.muted.small", {}, "Next and Back, Blackout, a message to the people on stage, and the whole service to jump to any slide. A Bluetooth clicker or page-turner pedal paired with the tablet works too."),
        el("p.muted.small", {}, "To keep it on the home screen: Share → Add to Home Screen (iPad), or ⋮ → Add to Home screen (Android). Set the tablet's Auto-Lock to Never during the service. In the remote's settings (tap its name at the top), View only follows along without the buttons, for the clergy or a reader."),
        info.config.access_token ? null : el("p.muted.small", {}, "Anyone on this network who has the address can use the remote. To ask for an access code, set access_token in node.json (see the docs)."),
      ),
    );
  }

  const overlay = el(
    "div.modal-overlay",
    { onmousedown: (e) => e.target === overlay && close() },
    el(
      "div.modal.remote-modal",
      {},
      el("h3", {}, "Tablet remote", helpLink("Tablet-Remote")),
      body,
      connected,
      el("div.modal-actions", {}, el("button.primary", { onclick: close }, "Done")),
    ),
  );
  document.body.append(overlay);
}
