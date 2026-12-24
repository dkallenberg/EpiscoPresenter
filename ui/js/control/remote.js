// ⚙ Settings → Tablet remote…: the address (and QR code) a tablet opens to
// step through the service, and the tablets connected now. The page itself
// is served by the sync server (crates/episco-sync/remote/).

import { app, call, el, helpLink, toast } from "/js/control/util.js";

const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;

/** "· 2 tablets" for the link pill, or "". */
export function tabletWords(link) {
  const n = link?.remotes?.length ?? 0;
  return n ? ` · ${plural(n, "tablet", "tablets")}` : "";
}

/** The access code: what it is, changing it, turning it on or off. Each
 *  restarts the app, so it asks first. */
function accessCode({ role, access_token: current }) {
  const save = async (on, code, title, message) => {
    const also = role === "master" && on ? " Then type the same code on the live-stream computer (⚙ Settings → Connection to the other computer…), or it can't follow this one." : "";
    const ok = await call("confirm", { title, message: `${message}${also} EpiscoPresenter restarts, which closes the output screens: don't do this during a service.`, okLabel: "Save and restart" });
    if (ok) await call("access_code_save", { on, code });
  };
  if (!current) {
    return el(
      "div.remote-code",
      {},
      el("p.warn-note", {}, "There is no access code: anyone on this network who has the address can change the slides."),
      el("button.primary", { onclick: () => save(true, null, "Turn on an access code", "Tablets will need a code. Scan the QR code here again with each one.") }, "Turn on an access code"),
    );
  }
  const input = el("input", { value: current, autocomplete: "off", spellcheck: false, "aria-label": "Access code" });
  const change = () => {
    const code = input.value.trim();
    if (code === current) return toast("That is the code now. Type a different one, or choose New code.", "warn");
    if (code.length < 6 || /\s/.test(code)) return toast("The access code needs at least 6 letters or digits, without spaces.", "warn");
    save(true, code, "Change the access code", "Tablets using the old code are asked for the new one.");
  };
  return el(
    "div.remote-code",
    {},
    el("label.field", {}, el("span", {}, "Access code (the QR code includes it)"), input),
    el(
      "div.remote-code-actions",
      {},
      el("button", { onclick: change }, "Change"),
      el("button", { title: "Makes up a new one", onclick: () => save(true, null, "New access code", "Tablets using the old code are asked for the new one.") }, "New code"),
      el("button.link.small", { onclick: () => save(false, null, "Turn off the access code", "Anyone on this network who has the address will be able to change the slides.") }, "Turn off"),
    ),
  );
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
      ),
    );
  }
  const code = info.config.role === "slave" ? null : accessCode(info.config);

  const overlay = el(
    "div.modal-overlay",
    { onmousedown: (e) => e.target === overlay && close() },
    el(
      "div.modal.remote-modal",
      {},
      el("h3", {}, "Tablet remote", helpLink("Tablet-Remote")),
      body,
      code,
      connected,
      el("div.modal-actions", {}, el("button.primary", { onclick: close }, "Done")),
    ),
  );
  document.body.append(overlay);
}
