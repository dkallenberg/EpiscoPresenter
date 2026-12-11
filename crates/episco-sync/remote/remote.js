// The tablet remote. Connects to the sanctuary computer's sync server (the
// page's own address, /ws) as a `remote` client, or a `monitor` when set to
// view only, and speaks the protocol in crates/episco-sync/src/protocol.rs:
//
//   hello → welcome {state, service} → state / service on every change
//   command {command} for Next, Back, Blackout …; ping every 2 s.
//
// Plain JavaScript with no build step, served by the app itself.

const PROTOCOL_VERSION = 1;
const PING_EVERY = 2000;
const SILENT_FOR = 6000; // nothing heard this long: reconnect
const STAGE_PRESETS = ["Slow down", "Speed up", "Mic is off", "Stream is live"];
const LOOP_SECONDS = 9; // as ui/js/deckpdf.js: the deck's loop, the same on every screen

const $ = (id) => document.getElementById(id);

/** localStorage that never throws (private browsing, blocked storage). */
const store = {
  get(key, fallback = null) {
    try {
      return localStorage.getItem(`episco.remote.${key}`) ?? fallback;
    } catch {
      return fallback;
    }
  },
  set(key, value) {
    try {
      if (value == null || value === "") localStorage.removeItem(`episco.remote.${key}`);
      else localStorage.setItem(`episco.remote.${key}`, value);
    } catch {
      /* not kept */
    }
  },
};

/** Builds an element: h("div.a.b", {props}, ...children). Text is never HTML. */
function h(spec, props = {}, ...children) {
  const [tag, ...classes] = spec.split(".");
  const e = document.createElement(tag || "div");
  if (classes.length) e.className = classes.join(" ");
  for (const [k, v] of Object.entries(props ?? {})) {
    if (v == null || v === false) continue;
    if (k === "dataset") Object.assign(e.dataset, v);
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (k in e) e[k] = v;
    else e.setAttribute(k, v);
  }
  for (const c of children.flat()) if (c != null && c !== false) e.append(c);
  return e;
}

// ---------------------------------------------------------------------------
// Settings: name, access code, view only. An access code in the address
// (`?token=…`, as the sanctuary computer's link and QR code give it) is kept
// and taken out of the address bar.

const params = new URLSearchParams(location.search);
if (params.has("token")) {
  store.set("token", params.get("token"));
  history.replaceState(null, "", location.pathname);
}

const settings = {
  get name() {
    return store.get("name", "") || "Tablet";
  },
  get token() {
    return store.get("token", "");
  },
  get viewOnly() {
    return store.get("viewOnly") === "1";
  },
};

// ---------------------------------------------------------------------------
// The connection.

const link = {
  ws: null,
  online: false,
  server: "",
  /** Why the server refused us ("token", "version"): no retrying. */
  refused: null,
  message: "",
  lastHeard: 0,
  backoff: 250,
  retry: null,
  latency: null,
};

let state = null;
let service = null;

function connect() {
  clearTimeout(link.retry);
  if (link.ws) {
    link.ws.onclose = null;
    link.ws.close();
  }
  link.refused = null;
  link.message = "";
  const ws = new WebSocket(`${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/ws`);
  link.ws = ws;
  showStatus();
  ws.onopen = () => {
    link.lastHeard = Date.now();
    const hello = {
      type: "hello",
      protocol_version: PROTOCOL_VERSION,
      client_name: settings.name,
      role: settings.viewOnly ? "monitor" : "remote",
    };
    if (settings.token) hello.token = settings.token;
    ws.send(JSON.stringify(hello));
  };
  ws.onmessage = (e) => {
    if (ws !== link.ws) return;
    link.lastHeard = Date.now();
    let msg;
    try {
      msg = JSON.parse(e.data);
    } catch {
      return;
    }
    receive(msg);
  };
  ws.onclose = () => {
    if (ws !== link.ws) return;
    link.ws = null;
    link.online = false;
    link.latency = null;
    showStatus();
    if (!link.refused) {
      link.retry = setTimeout(connect, link.backoff);
      link.backoff = Math.min(link.backoff * 2, 5000);
    }
  };
}

function receive(msg) {
  switch (msg.type) {
    case "welcome":
      link.online = true;
      link.backoff = 250;
      link.server = msg.server_name || "the sanctuary computer";
      state = msg.state;
      setService(msg.service);
      break;
    case "state":
      if (state && msg.state.revision <= state.revision) return;
      state = msg.state;
      showState();
      break;
    case "service":
      if (state && msg.state.revision < state.revision) return;
      state = msg.state;
      setService(msg.service);
      break;
    case "pong":
      link.latency = Date.now() - msg.nonce;
      showStatus();
      return;
    case "error": {
      const m = String(msg.message ?? "");
      link.message = m;
      if (/token/i.test(m)) link.refused = "token";
      else if (/version/i.test(m)) link.refused = "version";
      // A view-only tablet that pressed something: nothing to do.
      if (/monitor/i.test(m)) return;
      break;
    }
  }
  showStatus();
}

setInterval(() => {
  const ws = link.ws;
  if (!ws || ws.readyState !== WebSocket.OPEN) return;
  if (link.online && Date.now() - link.lastHeard > SILENT_FOR) {
    // The network went away without closing the connection.
    link.online = false;
    ws.close();
    return;
  }
  try {
    ws.send(JSON.stringify({ type: "ping", nonce: Date.now() }));
  } catch {
    /* closing */
  }
}, PING_EVERY);

// A tablet put to sleep comes back with a dead connection: start again.
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState !== "visible") return;
  keepAwake();
  if (!link.ws || !link.online || Date.now() - link.lastHeard > SILENT_FOR) {
    link.backoff = 250;
    connect();
  }
});
window.addEventListener("online", () => {
  link.backoff = 250;
  connect();
});

/** Sends a command. Ignored (not queued) while not connected, so a stale
 *  Next never fires later. */
function send(command) {
  if (!link.online || settings.viewOnly || !link.ws) {
    flashStatus();
    return false;
  }
  link.ws.send(JSON.stringify({ type: "command", command }));
  navigator.vibrate?.(12);
  return true;
}

// ---------------------------------------------------------------------------
// The service: slides and positions, as PresentationState::apply has them.

const cues = () => service?.cues ?? [];

function slideCount(cue) {
  const c = cue.content;
  return c.kind === "liturgy" ? Math.max(1, c.slides.length) : Math.max(1, c.slides ?? 1);
}

function nextPosition(active) {
  const all = cues();
  if (!all.length) return null;
  if (!active) return { cue: 0, slide: 0 };
  if (active.slide + 1 < slideCount(all[active.cue])) return { cue: active.cue, slide: active.slide + 1 };
  if (active.cue + 1 < all.length) return { cue: active.cue + 1, slide: 0 };
  return null;
}

function prevPosition(active) {
  if (!active) return null;
  if (active.slide > 0) return { cue: active.cue, slide: active.slide - 1 };
  if (active.cue > 0) return { cue: active.cue - 1, slide: slideCount(cues()[active.cue - 1]) - 1 };
  return null;
}

const lineText = (line) => line.map((s) => s.text).join("");

/** One line, for the list of slides. */
function summary(cue, si) {
  const c = cue.content;
  if (c.kind === "announcements") return c.mode === "loop" ? "Announcements, repeating" : `Announcements slide ${si + 1}`;
  const slide = c.slides[si];
  if (!slide) return "(empty)";
  if (slide.operator) return `End of the reading · listen for “${slide.operator}”`;
  for (const b of slide.blocks) {
    if (b.kind === "paragraph" && b.role !== "Rubric") return b.lines.map(lineText).join(" ").replace(/\s+/g, " ").trim();
    if (b.kind === "image") return `♪ ${b.alt || "Music"}`;
  }
  return slide.heading ?? "";
}

const category = (cue) => String(cue.category ?? "").replace(/_/g, " ");

/** What a slide shows, as text: who speaks, the words, people's parts bold.
 *  The announcements deck as its pictures. */
function slideBody(pos, width = 1280) {
  if (!service) return [h("p.empty", {}, "No service is open on the sanctuary computer.")];
  if (!pos) {
    const fig = service.announcements_deck && deckFigure(1, width, true);
    if (fig) return [fig];
    return [
      h("p.title-slide", {}, "Before the service"),
      h("p.empty", {}, service.announcements_deck ? "The announcements, repeating every 9 seconds." : "Nothing on the screen yet. Press Next to begin."),
    ];
  }
  const cue = cues()[pos.cue];
  if (!cue) return [];
  const c = cue.content;
  if (c.kind === "announcements") {
    const fig = deckFigure(pos.slide + 1, width, c.mode === "loop");
    if (fig) return [fig];
    return [
      h("p.title-slide", {}, cue.title || "Announcements"),
      h("p.empty", {}, c.mode === "loop" ? "Google Slides, repeating every 9 seconds." : `Slide ${pos.slide + 1} of ${slideCount(cue)}.`),
    ];
  }
  const slide = c.slides[pos.slide];
  if (!slide) return [h("p.empty", {}, "(empty)")];
  const out = [];
  if (slide.operator) {
    out.push(
      h(
        "div.operator",
        {},
        "Only here: both screens keep the slide before. Press Next when the reader reaches",
        h("q", {}, slide.operator),
      ),
    );
    return out;
  }
  if (slide.heading && (slide.section_start || !slide.blocks.length)) {
    out.push(h(slide.blocks.length ? "h3" : "p.title-slide", {}, slide.heading));
  }
  for (const b of slide.blocks) {
    if (b.kind === "paragraph") {
      const role = b.role ?? null;
      const rubric = role === "Rubric";
      const people = role === "People" || role === "All";
      out.push(
        h(
          `div.para${rubric ? ".rubric" : ""}${people ? ".people" : ""}`,
          {},
          role && !rubric ? h("span.role", {}, role) : null,
          b.lines.map((line) => {
            const text = lineText(line);
            const indent = text.match(/^\t*/)[0].length;
            const e = h("div.line", {}, line.map((s, i) => {
              const t = i === 0 ? s.text.replace(/^\t+/, "") : s.text;
              return s.bold ? h("strong", {}, t) : s.italic ? h("em", {}, t) : t;
            }));
            if (indent) e.style.paddingLeft = `${indent * 1.2}em`;
            return e;
          }),
        ),
      );
    } else if (b.kind === "image") {
      out.push(h("p.music", {}, `♪ ${b.alt || "Music"}`));
    } else if (b.kind === "heading") {
      out.push(h("h3", {}, b.text));
    }
  }
  if (!out.length) out.push(h("p.empty", {}, "(nothing to read on this slide)"));
  return out;
}

function headFor(pos) {
  if (!pos) return { title: "Before the service", count: "" };
  const cue = cues()[pos.cue];
  if (!cue) return { title: "", count: "" };
  const n = slideCount(cue);
  return { title: `${pos.cue + 1}. ${cue.title}`, count: n > 1 ? `${pos.slide + 1} of ${n}` : "" };
}

// ---------------------------------------------------------------------------
// The announcements deck as pictures. The sanctuary computer sends its
// downloaded copy of the Google Slides deck as a PDF (/deck.pdf) and pdf.js
// (served beside this page) draws its pages, as the computer does.

const deck = {
  key: null, // the deck (and its slide count) loaded
  doc: null,
  tag: null, // the PDF's version (ETag), to notice a new download
  pages: 0,
  loading: false,
  failedAt: 0,
  images: new Map(), // "page@width" -> Promise<url|null>
};

/** The slide a looping deck shows now (1-based), as on the screens. */
const loopSlide = (pages, now = Date.now()) => (pages > 0 ? (Math.floor(now / (LOOP_SECONDS * 1000)) % pages) + 1 : 1);

let pdfjs = null;
async function pdfLib() {
  if (!pdfjs) {
    // pdf.js 4 needs this; older tablets lack it.
    Promise.withResolvers ??= function () {
      let resolve, reject;
      const promise = new this((a, b) => ((resolve = a), (reject = b)));
      return { promise, resolve, reject };
    };
    pdfjs = await import("./pdf.min.mjs");
    pdfjs.GlobalWorkerOptions.workerSrc = new URL("pdf.worker.min.mjs", location.href).href;
  }
  return pdfjs;
}

/** Loads the service's deck when it is new or changed, and draws again once
 *  it has. A deck the computer has no copy of yet is asked for again later. */
function loadDeck() {
  const url = service?.announcements_deck || null;
  const key = url ? `${url}#${service.deck_slides ?? ""}` : null;
  if (key === deck.key && (deck.doc || deck.loading || Date.now() - deck.failedAt < 20000)) return;
  if (key !== deck.key) {
    deck.images.forEach((p) => p.then((u) => u && URL.revokeObjectURL(u)));
    Object.assign(deck, { key, doc: null, pages: 0, failedAt: 0, images: new Map() });
  }
  if (!url) return;
  deck.loading = true;
  (async () => {
    const lib = await pdfLib();
    const q = settings.token ? `?token=${encodeURIComponent(settings.token)}` : "";
    const r = await fetch(`deck.pdf${q}`, { cache: "no-store" });
    if (!r.ok) throw new Error(`deck: ${r.status}`);
    deck.tag = r.headers.get("ETag");
    const data = new Uint8Array(await r.arrayBuffer());
    return lib.getDocument({ data, isEvalSupported: false }).promise;
  })()
    .then((doc) => {
      if (deck.key !== key) return;
      deck.images.forEach((p) => p.then((u) => u && URL.revokeObjectURL(u)));
      deck.images = new Map();
      deck.doc = doc;
      deck.pages = doc.numPages;
      buildList();
      showState();
    })
    .catch((e) => {
      console.warn("announcements deck:", e);
      if (deck.key === key) deck.failedAt = Date.now();
    })
    .finally(() => {
      if (deck.key === key) deck.loading = false;
    });
}

// The sanctuary computer downloads the deck again when it opens the service
// (Google Slides may have changed): every minute, ask whether it is new.
setInterval(async () => {
  if (!deck.doc || deck.loading || !deck.tag || !link.online) return;
  const q = settings.token ? `?token=${encodeURIComponent(settings.token)}` : "";
  try {
    const r = await fetch(`deck.pdf${q}`, { method: "HEAD", cache: "no-store", headers: { "If-None-Match": deck.tag } });
    if (r.ok && r.headers.get("ETag") !== deck.tag) {
      deck.loading = false;
      deck.doc = null;
      deck.failedAt = 0;
      loadDeck();
    }
  } catch {
    /* asked again next minute */
  }
}, 60000);

/** A picture of page `n` about `width` pixels wide: a promise of its URL. */
function deckImage(n, width) {
  const k = `${n}@${width}`;
  if (!deck.images.has(k)) {
    const doc = deck.doc;
    deck.images.set(
      k,
      (async () => {
        if (!doc || n < 1 || n > doc.numPages) return null;
        const page = await doc.getPage(n);
        const base = page.getViewport({ scale: 1 });
        const viewport = page.getViewport({ scale: width / base.width });
        const canvas = document.createElement("canvas");
        canvas.width = Math.round(viewport.width);
        canvas.height = Math.round(viewport.height);
        await page.render({ canvasContext: canvas.getContext("2d"), viewport }).promise;
        const blob = await new Promise((r) => canvas.toBlob(r, "image/jpeg", 0.85));
        return blob ? URL.createObjectURL(blob) : null;
      })().catch(() => null),
    );
  }
  return deck.images.get(k);
}

/** Shows page `n` in `img` (once it is drawn, if `img` still wants it). */
function showPage(img, n) {
  img.dataset.page = n;
  deckImage(n, Number(img.dataset.width)).then((u) => {
    if (u && Number(img.dataset.page) === n) img.src = u;
  });
}

/** A deck picture: page `n`, or the one showing now when it loops. */
function deckPicture(n, width, { loop = false, cls = "deck-img" } = {}) {
  const img = h(`img.${cls}`, { alt: "", decoding: "async", dataset: { width } });
  if (loop) img.dataset.loop = "1";
  showPage(img, loop ? loopSlide(deck.pages) : n);
  return img;
}

const loopWords = (k) => `Slide ${k} of ${deck.pages} · repeating every ${LOOP_SECONDS} seconds`;

/** The deck at a position: its picture and which slide, or null without one. */
function deckFigure(n, width, loop) {
  if (!deck.pages) return null;
  const caption = h("figcaption", {}, loop ? loopWords(loopSlide(deck.pages)) : `Slide ${n} of ${deck.pages}`);
  if (loop) caption.dataset.loopCaption = "1";
  return h("figure.deck", {}, deckPicture(n, width, { loop }), caption);
}

/** Every slide of a looping deck, small; the one showing now marked. */
function deckStrip() {
  if (!deck.pages) return null;
  const now = loopSlide(deck.pages);
  return h(
    "div.deck-strip",
    {},
    Array.from({ length: deck.pages }, (_, i) => {
      const img = deckPicture(i + 1, 240, { cls: "deck-thumb" });
      img.dataset.stripPage = i + 1;
      if (i + 1 === now) img.classList.add("showing");
      return img;
    }),
  );
}

// Loops move on every 9 seconds, in step with the screens.
setInterval(() => {
  if (!deck.pages) return;
  const now = loopSlide(deck.pages);
  document.querySelectorAll("img[data-loop]").forEach((img) => {
    if (Number(img.dataset.page) !== now) showPage(img, now);
  });
  document.querySelectorAll("[data-loop-caption]").forEach((c) => (c.textContent = loopWords(now)));
  document
    .querySelectorAll(".deck-strip .deck-thumb")
    .forEach((img) => img.classList.toggle("showing", Number(img.dataset.stripPage) === now));
}, 500);

// ---------------------------------------------------------------------------
// Drawing.

const same = (a, b) => (a == null && b == null) || (a && b && a.cue === b.cue && a.slide === b.slide);

function setService(s) {
  service = s ?? null;
  loadDeck();
  buildList();
  showState();
}

function showState() {
  const active = state?.active ?? null;
  const next = nextPosition(active);

  const now = headFor(active);
  $("now-title").textContent = now.title;
  $("now-count").textContent = now.count;
  $("now-body").replaceChildren(...slideBody(active));
  $("now-body").scrollTop = 0;

  const after = next ? headFor(next) : { title: service ? "The end of the service" : "", count: "" };
  $("next-title").textContent = after.title;
  $("next-count").textContent = after.count;
  $("next-body").replaceChildren(...(next ? slideBody(next, 800) : []));
  $("next-body").scrollTop = 0;

  // What the screen is doing besides the slide.
  const flags = [];
  if (state?.stage_message) {
    flags.push(
      h(
        "div.flag.message",
        {},
        state.stage_message,
        settings.viewOnly ? null : h("button", { type: "button", onclick: () => send({ type: "clear_stage_message" }) }, "Clear"),
      ),
    );
  }
  if (state?.blackout) flags.push(h("span.flag.black", {}, "Sanctuary screen black"));
  if (state?.camera) flags.push(h("span.flag.black", {}, "Camera on the sanctuary screen"));
  if (state?.text_cleared) flags.push(h("span.flag", {}, "Words hidden"));
  if (state?.media_cleared) flags.push(h("span.flag", {}, "Pictures hidden"));
  $("flags").replaceChildren(...flags);

  showControls();
  highlightList(active, next);
}

/** The buttons: what can be pressed now. */
function showControls() {
  const active = state?.active ?? null;
  const blackout = $("btn-blackout");
  blackout.classList.toggle("on", Boolean(state?.blackout));
  blackout.disabled = !link.online || Boolean(state?.blackout_locked);
  blackout.textContent = state?.blackout_locked ? (state.blackout ? "Blackout (locked)" : "Blackout locked") : state?.blackout ? "Blackout on" : "Blackout";

  const camera = $("btn-camera");
  camera.classList.toggle("on", Boolean(state?.camera));
  camera.disabled = !link.online;
  camera.textContent = state?.camera ? "Camera on" : "Camera";

  $("btn-next").disabled = !link.online || !nextPosition(active);
  $("btn-prev").disabled = !link.online || !prevPosition(active);
  for (const id of ["btn-clear-text", "btn-clear-all", "btn-message"]) $(id).disabled = !link.online;
}

let openItems = new Set();
let lastActiveCue;

function buildList() {
  const list = $("list");
  const all = cues();
  if (!service) {
    list.replaceChildren(h("p.empty", {}, link.online ? "No service is open on the sanctuary computer." : ""));
    return;
  }
  const ids = new Set(all.map((c) => c.id));
  openItems = new Set([...openItems].filter((id) => ids.has(id)));

  const pre = h(
    "section.item.pre",
    { dataset: { cue: "pre" } },
    h(
      "button.item-head",
      {
        type: "button",
        onclick: () => {
          if (settings.viewOnly || !state?.active) return;
          if (confirm("Go back to before the service? The announcements show again.")) send({ type: "reset" });
        },
      },
      h("span.item-num", {}, "–"),
      h("span.item-name", {}, h("strong", {}, "Before the service"), h("small", {}, service.announcements_deck ? "The announcements, repeating" : "Nothing on the screen")),
    ),
    service.announcements_deck ? deckStrip() : null,
  );

  const items = all.map((cue, ci) => {
    const n = slideCount(cue);
    const announcements = cue.content.kind === "announcements";
    const slides = Array.from({ length: n }, (_, si) => {
      const operator = cue.content.kind === "liturgy" && cue.content.slides[si]?.operator;
      // A single pass through the deck: each slide's picture.
      if (announcements && cue.content.mode !== "loop" && deck.pages) {
        return h(
          "button.slide.deck-slide",
          { type: "button", dataset: { cue: ci, slide: si }, onclick: () => send({ type: "go_to", cue: ci, slide: si }) },
          h("span.n", {}, String(si + 1)),
          deckPicture(si + 1, 240, { cls: "deck-thumb" }),
        );
      }
      return h(
        `button.slide${operator ? ".operator-step" : ""}`,
        {
          type: "button",
          dataset: { cue: ci, slide: si },
          onclick: () => send({ type: "go_to", cue: ci, slide: si }),
        },
        h("span.n", {}, String(si + 1)),
        h("span.s", {}, summary(cue, si)),
      );
    });
    const item = h(
      `section.item${openItems.has(cue.id) ? ".open" : ""}`,
      { dataset: { cue: ci, id: cue.id } },
      h(
        "button.item-head",
        {
          type: "button",
          onclick: () => {
            item.classList.toggle("open");
            if (item.classList.contains("open")) openItems.add(cue.id);
            else openItems.delete(cue.id);
          },
        },
        h("span.item-num", {}, String(ci + 1)),
        h("span.item-name", {}, h("strong", {}, cue.title || "(untitled)"), h("small", {}, `${category(cue)}${n > 1 ? ` · ${n} slides` : ""}`)),
        h("span.chev", { "aria-hidden": "true" }, "›"),
      ),
      h("div.slides", {}, slides),
    );
    // A loop: all its slides, the one showing now marked.
    if (announcements && cue.content.mode === "loop" && deck.pages) item.querySelector(".slides").append(deckStrip());
    return item;
  });

  list.replaceChildren(pre, ...items);
  if (!all.length) list.append(h("p.empty", {}, "This service has no items yet."));
  lastActiveCue = undefined;
}

function highlightList(active, next) {
  const list = $("list");
  list.querySelectorAll(".item.current").forEach((e) => e.classList.remove("current"));
  list.querySelectorAll(".slide.on-air, .slide.is-next").forEach((e) => e.classList.remove("on-air", "is-next"));
  const key = active ? active.cue : "pre";
  const item = list.querySelector(`.item[data-cue="${key}"]`);
  item?.classList.add("current");
  if (active) list.querySelector(`.slide[data-cue="${active.cue}"][data-slide="${active.slide}"]`)?.classList.add("on-air");
  if (next) list.querySelector(`.slide[data-cue="${next.cue}"][data-slide="${next.slide}"]`)?.classList.add("is-next");

  // A new item on air opens in the list and scrolls into view.
  if (key !== lastActiveCue) {
    lastActiveCue = key;
    if (item && active) {
      item.classList.add("open");
      openItems.add(item.dataset.id);
    }
    item?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }
  if (active) list.querySelector(".slide.on-air")?.scrollIntoView({ block: "nearest", behavior: "smooth" });
}

// ---------------------------------------------------------------------------
// Status.

function showStatus() {
  const s = $("status");
  const box = $("offline");
  s.classList.toggle("ok", link.online);
  s.classList.toggle("bad", Boolean(link.refused));
  if (link.online) {
    s.textContent = `${link.server}${settings.viewOnly ? " · view only" : ""}`;
    s.title = `Connected to ${link.server}${link.latency != null ? ` · delay ${link.latency} ms` : ""}`;
    box.hidden = true;
  } else {
    s.textContent = link.refused ? "Not connected" : "Connecting…";
    s.title = link.message;
    let text = "Connecting to the sanctuary computer…";
    if (link.refused === "token") text = settings.token ? "The access code is not right. Type the one set on the sanctuary computer." : "The sanctuary computer needs an access code.";
    else if (link.refused === "version") text = "EpiscoPresenter has been updated: reload this page.";
    else if (link.server) text = `Lost the connection to ${link.server}. Trying again…`;
    $("offline-text").textContent = text;
    $("offline-settings").hidden = link.refused !== "token";
    box.hidden = false;
    if (link.refused === "version") $("offline-settings").hidden = true;
  }
  document.body.classList.toggle("view-only", settings.viewOnly);
  showControls();
}

function flashStatus() {
  const s = $("status");
  s.animate?.([{ transform: "scale(1)" }, { transform: "scale(1.08)" }, { transform: "scale(1)" }], { duration: 250 });
}

// ---------------------------------------------------------------------------
// Buttons and keys.

function press(button, command) {
  if (button.disabled) return;
  button.classList.add("pressed");
  setTimeout(() => button.classList.remove("pressed"), 120);
  send(command);
}

$("btn-next").addEventListener("click", (e) => press(e.currentTarget, { type: "next" }));
$("btn-prev").addEventListener("click", (e) => press(e.currentTarget, { type: "prev" }));
$("btn-blackout").addEventListener("click", () => send({ type: "toggle_blackout" }));
$("btn-camera").addEventListener("click", () => send({ type: "toggle_camera" }));
$("btn-clear-text").addEventListener("click", () => send({ type: "clear_text" }));
$("btn-clear-all").addEventListener("click", () => send({ type: "clear_all" }));

// A clicker or keyboard: → / Page Down / Space for Next, ← / Page Up for
// Back (what presentation clickers and page-turner pedals send), B for
// Blackout.
document.addEventListener("keydown", (e) => {
  if (e.target.closest?.("input, textarea, dialog") || e.metaKey || e.ctrlKey || e.altKey) return;
  const key = e.key;
  if (["ArrowRight", "ArrowDown", "PageDown", " ", "Enter"].includes(key)) press($("btn-next"), { type: "next" });
  else if (["ArrowLeft", "ArrowUp", "PageUp", "Backspace"].includes(key)) press($("btn-prev"), { type: "prev" });
  else if (key === "b" || key === "B" || key === ".") send({ type: "toggle_blackout" });
  else return;
  e.preventDefault();
});

// Portrait: Now or the service list.
document.querySelectorAll("[data-view]").forEach((b) =>
  b.addEventListener("click", () => {
    if (b.tagName !== "BUTTON") return;
    $("main").dataset.view = b.dataset.view;
    document.querySelectorAll("button[data-view]").forEach((x) => x.classList.toggle("active", x === b));
    store.set("view", b.dataset.view);
  }),
);
{
  const view = store.get("view");
  if (view) document.querySelector(`button[data-view="${view}"]`)?.click();
}

// The stage message.
{
  const dlg = $("dlg-message");
  const text = $("msg-text");
  $("msg-quick").replaceChildren(
    ...STAGE_PRESETS.map((p) =>
      h("button.tool", { type: "button", onclick: () => { send({ type: "stage_message", text: p }); dlg.close("cancel"); } }, p),
    ),
  );
  $("btn-message").addEventListener("click", () => {
    text.value = "";
    $("msg-clear").disabled = !state?.stage_message;
    dlg.showModal();
    text.focus();
  });
  dlg.addEventListener("close", () => {
    if (dlg.returnValue === "send" && text.value.trim()) send({ type: "stage_message", text: text.value.trim() });
    if (dlg.returnValue === "clear") send({ type: "clear_stage_message" });
  });
}

// Settings.
{
  const dlg = $("dlg-settings");
  const open = () => {
    $("set-name").value = store.get("name", "");
    $("set-token").value = settings.token;
    $("set-view-only").checked = settings.viewOnly;
    $("settings-status").textContent = link.online
      ? `Connected to ${link.server}${link.latency != null ? ` · delay ${link.latency} ms` : ""}.`
      : link.message || "Not connected.";
    dlg.showModal();
    if (link.refused === "token") $("set-token").focus();
  };
  $("status").addEventListener("click", open);
  $("offline-settings").addEventListener("click", open);
  dlg.addEventListener("close", () => {
    if (dlg.returnValue !== "save") return;
    store.set("name", $("set-name").value.trim());
    store.set("token", $("set-token").value);
    store.set("viewOnly", $("set-view-only").checked ? "1" : null);
    link.backoff = 250;
    connect();
  });
}

// Keep the screen on while the remote is open (browsers allow this only on
// some connections; otherwise set the tablet's auto-lock to Never).
let wakeLock = null;
async function keepAwake() {
  try {
    if (!wakeLock || wakeLock.released) wakeLock = await navigator.wakeLock?.request("screen");
  } catch {
    /* not allowed here */
  }
}

keepAwake();
showStatus();
connect();
