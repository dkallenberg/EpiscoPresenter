// Small DOM and app-state helpers shared by the control-window modules.

import { invoke, logError } from "/js/bridge.js";

/** el("div#id.cls1.cls2", {attrs / on* handlers / dataset}, ...children) */
export function el(spec, props = {}, ...children) {
  // "tag", then any mix of ".class" and "#id" parts, in any order.
  const tag = spec.match(/^[a-z0-9]*/i)[0] || "div";
  const node = document.createElement(tag);
  const id = spec.match(/#([\w-]+)/);
  if (id) node.id = id[1];
  const classes = [...spec.matchAll(/\.([\w-]+)/g)].map((m) => m[1]);
  if (classes.length) node.className = classes.join(" ");
  for (const [k, v] of Object.entries(props ?? {})) {
    if (v == null || v === false) continue;
    if (k.startsWith("on") && typeof v === "function") node.addEventListener(k.slice(2), v);
    else if (k === "dataset") Object.assign(node.dataset, v);
    else if (k === "style" && typeof v === "object") Object.assign(node.style, v);
    else if (k in node && k !== "list") node[k] = v;
    else node.setAttribute(k, v === true ? "" : v);
  }
  for (const c of children.flat()) if (c != null && c !== false) node.append(c);
  return node;
}

export function debounce(fn, ms) {
  let t;
  const wrapped = (...args) => {
    clearTimeout(t);
    t = setTimeout(() => fn(...args), ms);
  };
  wrapped.flush = (...args) => {
    clearTimeout(t);
    fn(...args);
  };
  wrapped.cancel = () => clearTimeout(t);
  return wrapped;
}

export const titleCase = (key) => (key ?? "").replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());

// ---------- toasts ----------
export function toast(message, kind = "info") {
  let host = document.getElementById("toasts");
  if (!host) document.body.append((host = el("div", { id: "toasts" })));
  const t = el(`div.toast.${kind}`, {}, message);
  host.append(t);
  setTimeout(() => t.classList.add("leaving"), kind === "error" ? 7000 : 3500);
  setTimeout(() => t.remove(), kind === "error" ? 7600 : 4100);
}

// ---------- help ----------
/** Opens a page of the user guide (the project's wiki) in the browser:
 *  `page` is a wiki page, with a section if wanted
 *  ("Bulletin-and-Script#reading-texts"); none for the guide's Home. */
export const openHelp = (page = null) => call("open_help", { page });

/** The ? in a circle beside a window's title: opens its page of the guide. */
export const helpLink = (page) =>
  el("button.help-link", { type: "button", title: "Help: open this part of the user guide in the browser", "aria-label": "Help", onclick: (e) => (e.stopPropagation(), openHelp(page)) }, "?");

/** invoke() that reports failures as an error toast and returns undefined. */
export async function call(cmd, args) {
  try {
    return await invoke(cmd, args);
  } catch (e) {
    logError(`${cmd}: ${e}`);
    toast(friendly(String(e)), "error");
    return undefined;
  }
}

/** Errors in a parish's words, with what to do next. The technical detail
 *  stays at the end, for whoever helps. */
const ADVICE = [
  [/^no service is (loaded|open)/i, "Open a service first: ☰ Services."],
  [/^no such (item|cue)/i, "That part of the service is no longer there (it may have been changed on another computer). Choose it again in the service list."],
  [/could not (reach google slides|download the deck)/i, "Check the internet connection, and that the presentation is shared as “Anyone with the link can view”."],
  [/^could not (save|create|write|replace|copy|delete)/i, "Check that the folder can be reached (is Google Drive running?) and that the disk is not full, then try again."],
  [/^could not (read|open)/i, "The file may have been moved, renamed or deleted. Choose it again."],
  [/not a bible json file/i, "Choose the Bible file prepared for EpiscoBulletin (Library → Reading texts explains it)."],
  [/^invalid service plan/i, "The service file is damaged. Open another service, or make a new one."],
  [/sync server could not listen/i, "Another copy of EpiscoPresenter may be running on this computer. Quit it and start again."],
];

export function friendly(message) {
  const m = String(message ?? "").replace(/^Error:\s*/, "");
  const advice = ADVICE.find(([re]) => re.test(m))?.[1];
  const sentence = m ? m[0].toUpperCase() + m.slice(1) : "Something went wrong.";
  if (!advice) return sentence;
  return `${sentence.replace(/[.:]?$/, ".")} ${advice}`;
}

export function reportWarnings(warnings) {
  if (warnings?.length) toast(`${warnings.length} warning(s): ${warnings.slice(0, 3).join(" · ")}`, "warn");
}

// ---------- navigation (mirrors episco_core::state) ----------
export function slideCount(cue) {
  return cue.content.kind === "liturgy" ? Math.max(1, cue.content.slides.length) : 1;
}

export function nextPosition(service, active) {
  const cues = service?.cues ?? [];
  if (!cues.length) return null;
  if (!active) return { cue: 0, slide: 0 };
  if (active.slide + 1 < slideCount(cues[active.cue])) return { cue: active.cue, slide: active.slide + 1 };
  if (active.cue + 1 < cues.length) return { cue: active.cue + 1, slide: 0 };
  return null;
}

/** Plain-text summary of a slide for labels. */
export function slideSummary(slide) {
  if (!slide) return "";
  for (const b of slide.blocks) {
    if (b.kind === "paragraph" && b.role !== "Rubric") return b.lines.map((l) => l.map((s) => s.text).join("")).join(" ");
    if (b.kind === "image") return `♪ ${b.alt || b.src}`;
  }
  return "";
}

/**
 * Tabs for a dialog box: `list` is [[key, label, pane]], one pane showing
 * at a time (the others hidden, keeping what was typed in them). The arrow
 * keys move between the tabs. Returns the row of tabs and `show(key)`.
 */
export function tabbed(list, start = list[0][0]) {
  const show = (key) => {
    list.forEach(([k, , pane], i) => {
      const on = k === key;
      buttons[i].classList.toggle("active", on);
      buttons[i].setAttribute("aria-selected", String(on));
      buttons[i].tabIndex = on ? 0 : -1;
      pane.hidden = !on;
    });
  };
  const buttons = list.map(([key, label, pane]) => {
    pane.setAttribute("role", "tabpanel");
    pane.setAttribute("aria-label", label);
    return el("button", { type: "button", role: "tab", onclick: () => show(key) }, label);
  });
  const bar = el(
    "div.seg.dialog-tabs",
    {
      role: "tablist",
      onkeydown: (e) => {
        const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
        if (!step) return;
        e.preventDefault();
        const i = (buttons.indexOf(e.target) + step + list.length) % list.length;
        show(list[i][0]);
        buttons[i].focus();
      },
    },
    buttons,
  );
  show(list.some(([k]) => k === start) ? start : list[0][0]);
  return { bar, show };
}

// ---------- tiny pub/sub app context ----------
export const app = {
  snap: null,
  vocab: null,
  readonly: false,
  /** "presenter" or "planner" (EpiscoBulletin). */
  mode: "presenter",
  selectedId: null, // cue shown in the slide grid / editor
  listeners: new Set(),
  on(fn) {
    this.listeners.add(fn);
  },
  /** what: "service" | "state" | "link" | "selection" */
  emit(what) {
    for (const fn of this.listeners) fn(what);
  },
  get service() {
    return this.snap?.service ?? null;
  },
  get state() {
    return this.snap?.state ?? {};
  },
  selectedIndex() {
    return this.service?.cues.findIndex((c) => c.id === this.selectedId) ?? -1;
  },
  selectedCue() {
    return this.service?.cues.find((c) => c.id === this.selectedId) ?? null;
  },
  select(id) {
    if (this.selectedId === id) return;
    this.selectedId = id;
    this.emit("selection");
  },
};

/** Clergy styles offered for a person's title (the preacher, the staff). */
export const HONORIFICS = ["The Rev.", "The Very Rev.", "The Rt. Rev.", "The Most Rev.", "The Ven.", "The Rev. Canon", "The Rev. Dr.", "The Rev. Deacon", "Br.", "Sr.", "Dr.", "Mr.", "Ms.", "Mrs."];
