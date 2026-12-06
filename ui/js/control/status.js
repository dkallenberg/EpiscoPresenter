// The status pill in the top bar (EpiscoPresenter): the connection with the
// other computer and the tablets in a few words, gold when something needs
// attention (the connection, or the parish library folder). Click it for the
// details and a way to each setting: Connection, Tablet remote, the parish
// library folder and Updates.

import { app, el } from "/js/control/util.js";
import { openConnection } from "/js/control/connection.js";
import { openRemote, tabletWords } from "/js/control/remote.js";
import { openUpdates } from "/js/control/update.js";
import { openLibrarySettings } from "/js/control/storage.js";

const $ = (id) => document.getElementById(id);

/** The connection, in a parish's words. */
export function linkWords(link) {
  if (link.role === "slave") {
    return link.online
      ? { text: `Following ${link.peer || "the sanctuary computer"} ✓`, ok: true }
      : { text: "Not connected to the sanctuary computer", ok: false, warn: true };
  }
  if (link.role === "master") {
    if (link.peer) return { text: "Live stream connected ✓", ok: true };
    return link.online ? { text: "Waiting for the live-stream computer", ok: false } : { text: "Network not available", ok: false, warn: true };
  }
  return { text: "One computer", ok: true };
}

/** The parish library folder as the ⚙ menu shows it (storage.js keeps it). */
function library() {
  const b = $("btn-library-folder");
  return {
    text: (b?.textContent ?? "").replace(/…$/, "").replace(/^⚠\s*/, ""),
    detail: b?.title ?? "",
    // storage.js marks the ⚙ button only when the folder cannot be reached.
    trouble: Boolean($("btn-menu")?.classList.contains("warn")),
  };
}

function section(head, lines, label, action, warn = false) {
  return el(
    `div.status-sec${warn ? ".warn" : ""}`,
    {},
    el("div.menu-head", {}, head),
    ...lines.filter(Boolean).map((t, i) => el(i ? "div.status-detail" : "div.status-line", {}, t)),
    el("button.small", { onclick: () => { close(); action(); } }, label),
  );
}

function renderPop() {
  const pop = $("status-pop");
  const link = app.snap?.link ?? {};
  const words = linkWords(link);
  const tablets = link.remotes ?? [];
  const lib = library();
  pop.replaceChildren(
    section(
      "Connection",
      [
        words.text,
        link.endpoint ? `Address: ${link.endpoint}` : "",
        link.latency_us != null ? `Delay: ${(link.latency_us / 1000).toFixed(1)} ms` : "",
        link.error ?? "",
      ],
      "Connection to the other computer…",
      () => openConnection(),
      Boolean(words.warn),
    ),
    section("Tablet remote", [tablets.length ? tablets.join(", ") : "No tablets connected"], "Tablet remote…", () => openRemote()),
    section("Parish library", [lib.trouble ? `⚠ ${lib.text}` : lib.text, lib.detail], "Parish library folder…", () => openLibrarySettings(false), lib.trouble),
    section("This computer", [], "Updates…", () => openUpdates()),
  );
}

const close = () => {
  $("status-pop").hidden = true;
  $("link").setAttribute("aria-expanded", "false");
};

export function renderStatus() {
  const pill = $("link");
  if (!pill || !app.snap) return;
  const link = app.snap.link ?? {};
  const { text, ok, warn } = linkWords(link);
  const lib = library();
  pill.querySelector(".status-text").textContent = text + tabletWords(link) + (lib.trouble ? " · ⚠ Library folder" : "");
  pill.classList.toggle("ok", ok && !lib.trouble);
  pill.classList.toggle("warn", Boolean(warn) || lib.trouble);
  if (!$("status-pop").hidden) renderPop();
}

export function initStatus() {
  const pill = $("link");
  const pop = $("status-pop");
  pill.addEventListener("click", (e) => {
    e.stopPropagation();
    const opening = pop.hidden;
    if (opening) renderPop();
    pop.hidden = !opening;
    pill.setAttribute("aria-expanded", String(opening));
  });
  pop.addEventListener("click", (e) => e.stopPropagation());
  document.addEventListener("click", close);
  document.addEventListener("keydown", (e) => e.key === "Escape" && close());
  // The library folder's state arrives from storage.js on its own.
  document.addEventListener("episco:status", renderStatus);
}
