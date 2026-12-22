// Built-in backgrounds, drawn as SVG in the cue's liturgical colour.
//
// They reproduce the geometry of the parish's slide designs (stained-glass
// bands and panels, brick borders) so that the text boxes in render.js line up
// whether a cue uses a built-in or the parish's own PNG with the same layout.
// All coordinates are on the 1920x1080 stage.

const W = 1920;
const H = 1080;

// Base glass colour per liturgical colour; tints are mixed toward white.
const BASE = {
  Green: { glass: "#5f8f3e", panel: "#638c45", light: "#dfe3d9" },
  Violet: { glass: "#6a3f8f", panel: "#5a3a78", light: "#e4dfe9" },
  White: { glass: "#c3a24a", panel: "#9c8443", light: "#efebdf" },
  Red: { glass: "#a8352d", panel: "#8e3a33", light: "#efe0dd" },
  Blue: { glass: "#3561a8", panel: "#3a5f8f", light: "#dfe5ee" },
  Black: { glass: "#6b6b6b", panel: "#3e3e3e", light: "#e4e4e4" },
};
const BRICK = "#b5803a";
const LEAD = "#1b1b1b"; // the "lead" lines between glass panes

function mix(hex, toward, t) {
  const p = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const [a, b] = [p(hex), p(toward)];
  return `#${a.map((v, i) => Math.round(v + (b[i] - v) * t).toString(16).padStart(2, "0")).join("")}`;
}

// Deterministic RNG so a background never changes between renders.
function rng(seed) {
  let h = 2166136261;
  for (const c of seed) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
  return () => {
    h += 0x6d2b79f5;
    let t = h;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Stained glass filling a rectangle: recursive guillotine cuts. */
function glass(out, rand, base, x, y, w, h, cell = 150) {
  const tints = [0.05, 0.25, 0.42, 0.58, 0.7, 0.8];
  const split = (x, y, w, h, depth) => {
    const big = w > cell * 1.4 || h > cell * 1.1;
    if ((big || (depth < 2 && rand() < 0.5)) && (w > 40 && h > 30)) {
      if (w / h > 1.3 || (w / h > 0.7 && rand() < 0.5)) {
        const cut = Math.round(w * (0.3 + rand() * 0.4));
        split(x, y, cut, h, depth + 1);
        split(x + cut, y, w - cut, h, depth + 1);
      } else {
        const cut = Math.round(h * (0.3 + rand() * 0.4));
        split(x, y, w, cut, depth + 1);
        split(x, y + cut, w, h - cut, depth + 1);
      }
      return;
    }
    const fill = mix(base, "#ffffff", tints[Math.floor(rand() * tints.length)]);
    out.push(`<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${fill}" stroke="${LEAD}" stroke-width="4"/>`);
  };
  split(x, y, w, h, 0);
}

/** A row or column of bricks (the brown borders in the parish designs). */
function bricks(out, x, y, w, h, vertical = false) {
  out.push(`<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${BRICK}" stroke="${LEAD}" stroke-width="3"/>`);
  const len = 120;
  if (vertical) for (let yy = y + len; yy < y + h; yy += len) out.push(`<line x1="${x}" y1="${yy}" x2="${x + w}" y2="${yy}" stroke="${LEAD}" stroke-width="3"/>`);
  else for (let xx = x + len; xx < x + w; xx += len) out.push(`<line x1="${xx}" y1="${y}" x2="${xx}" y2="${y + h}" stroke="${LEAD}" stroke-width="3"/>`);
}

function panel(out, id, x, y, w, h, color) {
  out.push(
    `<defs><linearGradient id="${id}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${mix(color, "#000000", 0.08)}"/><stop offset="1" stop-color="${mix(color, "#ffffff", 0.12)}"/></linearGradient></defs>`,
    `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="url(#${id})" stroke="${LEAD}" stroke-width="4"/>`,
  );
}

const DESIGNS = {
  // Sanctuary hymn words: black (a season's artwork may have its own).
  lyrics: (o) => {
    o.push(`<rect width="${W}" height="${H}" fill="#000"/>`);
  },
  // Sanctuary: glass bands top and bottom, light centre (prayers).
  "glass-light": (o, r, c) => {
    glass(o, r, c.glass, 0, 0, W, 92, 170);
    glass(o, r, c.glass, 0, 988, W, 92, 170);
    panel(o, "g", 0, 92, W, 896, c.light);
  },
  // Sanctuary: glass bands, panel in the liturgical colour (readings).
  "glass-dark": (o, r, c) => {
    glass(o, r, c.glass, 0, 0, W, 92, 170);
    glass(o, r, c.glass, 0, 988, W, 92, 170);
    panel(o, "g", 0, 92, W, 896, c.panel);
  },
  // Sanctuary: glass bands, charcoal centre (psalms).
  "glass-charcoal": (o, r, c) => {
    glass(o, r, c.glass, 0, 0, W, 92, 170);
    glass(o, r, c.glass, 0, 988, W, 92, 170);
    panel(o, "g", 0, 92, W, 896, "#353535");
  },
  // Stream: dark panel on the left between brick borders, glass on the right.
  "panel-dark": (o, r, c) => {
    glass(o, r, c.glass, 0, 0, 34, H, 90);
    bricks(o, 32, 0, 26, H, true);
    panel(o, "g", 58, 0, 835, H, c.panel);
    bricks(o, 893, 0, 36, H, true);
    glass(o, r, c.glass, 929, 0, W - 929, H, 160);
  },
  // Stream: light panel on the left (hymns), glass on the right.
  "panel-light": (o, r, c) => {
    glass(o, r, c.glass, 0, 0, 58, H, 90);
    panel(o, "g", 58, 0, 990, H, c.light);
    glass(o, r, c.glass, 1048, 0, W - 1048, H, 160);
  },
  // Welcome / postlude: camera window framed in brick, info bar beneath,
  // glass down both sides (measured from the parish template).
  window: (o, r, c) => {
    glass(o, r, c.glass, 0, 0, 182, H, 90);
    glass(o, r, c.glass, 1738, 0, W - 1738, H, 90);
    bricks(o, 182, 0, 26, 842, true);
    bricks(o, 1712, 0, 26, 842, true);
    panel(o, "w", 208, 0, 1504, 842, "#1f1f1f");
    bricks(o, 182, 842, 1556, 26);
    panel(o, "g", 182, 868, 1556, 212, c.panel);
  },
  // Stream: glass above, brick-framed bar across the bottom, label tag.
  "bar-bottom": (o, r, c) => {
    // Measured from the parish template: bricks 58.6–60.7% and 94.8–96.9%,
    // label tag x 4.9–24.8%, y 28.1–35.7%.
    glass(o, r, c.glass, 0, 0, W, 633, 170);
    bricks(o, 0, 633, W, 23);
    panel(o, "g", 0, 656, W, 368, c.panel);
    bricks(o, 0, 1024, W, 23);
    glass(o, r, c.glass, 0, 1047, W, 33, 170);
    o.push(`<rect x="94" y="303" width="382" height="83" fill="${BRICK}" stroke="${LEAD}" stroke-width="4"/>`);
  },
};

export const BUILTIN_LABELS = {
  "builtin:lyrics": "Hymn background (black, or the season's)",
  "builtin:glass-light": "Glass · light",
  "builtin:glass-dark": "Glass · colour",
  "builtin:glass-charcoal": "Glass · charcoal",
  "builtin:panel-dark": "Stream panel · colour",
  "builtin:panel-light": "Stream panel · light",
  "builtin:bar-bottom": "Stream bottom bar",
  "builtin:window": "Welcome window",
  "builtin:paper": "Old paper (reading text)",
  "builtin:paper-bar": "Old paper across the lower third (reading text)",
  "builtin:heavy-paper": "Heavy paper (reading text)",
  "builtin:heavy-paper-bar": "Heavy paper across the lower third (reading text)",
  "builtin:overlay": "Overlay: the text panel over the camera (keyed)",
  key: "Key colour (lower third)",
  camera: "Live camera: what the stream shows",
  "#000000": "Black",
};

const cache = new Map();

// The parish's own artwork, used in place of the drawn design where it
// exists (files in ui/backgrounds/<colour>/, bundled with the app). Add a
// colour by dropping files with these names into a new folder and listing
// it here.
/** The parish's artwork, a set per season. The roles are the built-in
 *  designs they replace; a role a set lacks falls back to the drawn design. */
/** The file each place's picture has in a set: what the place is for. */
export const FILE_NAMES = {
  "glass-light": "sanctuary-prayers",
  "glass-dark": "sanctuary-title",
  "glass-charcoal": "sanctuary-psalms",
  lyrics: "sanctuary-hymn",
  "panel-dark": "stream-prayers",
  "panel-light": "stream-hymn",
  "bar-bottom": "stream-bar-bottom",
  "lower-third": "stream-lower-third",
  "lower-third-frame": "stream-lower-third-box",
  window: "stream-welcome",
};
const file = (dir, role) => `/backgrounds/${dir}/${FILE_NAMES[role]}.webp`;
const set = (dir, extra = {}) => ({
  "panel-dark": file(dir, "panel-dark"),
  "panel-light": file(dir, "panel-light"),
  "bar-bottom": file(dir, "bar-bottom"),
  "lower-third": file(dir, "lower-third"),
  "glass-light": file(dir, "glass-light"),
  "glass-dark": file(dir, "glass-dark"),
  "glass-charcoal": file(dir, "glass-charcoal"),
  window: file(dir, "window"),
  frame: file(dir, "lower-third-frame"),
  ...extra,
});
const ARTWORK = {
  green: set("green"),
  // Christmas, Easter and the feasts.
  white: set("white", { lowerThirdText: "dark" }),
  // Advent (blue, or violet in Advent); the set has no charcoal glass.
  advent: set("advent", { "glass-charcoal": file("advent", "glass-dark") }),
  // Lent (violet); its dark glass serves for title cards and psalms alike.
  lent: set("lent", { "glass-charcoal": file("lent", "glass-dark") }),
  // Palm Sunday and Maundy Thursday (red in Holy Week), with its own hymn
  // background; its dark glass serves for psalms too.
  bloodRed: set("blood-red", { "glass-charcoal": file("blood-red", "glass-dark"), lyrics: file("blood-red", "lyrics") }),
  // Good Friday and Holy Saturday (black), with its own hymn background; it
  // has no welcome window (the drawn one is used).
  black: set("black", { window: null, lyrics: file("black", "lyrics") }),
  // Pentecost and the other red days.
  brightRed: set("bright-red"),
};

/** Which set of artwork a colour uses in a season: Advent's for blue (and
 *  for violet in Advent), Lent's for violet; Blood Red for red in Holy Week
 *  (Palm Sunday, Maundy Thursday), Bright Red for the other red days; Black
 *  for black (Good Friday, Holy Saturday). */
function artworkSet(color, season) {
  if (color === "Green") return ARTWORK.green;
  if (color === "White") return ARTWORK.white;
  if (color === "Blue" || (color === "Violet" && season === "Advent")) return ARTWORK.advent;
  if (color === "Violet") return ARTWORK.lent;
  if (color === "Red") return season === "HolyWeek" ? ARTWORK.bloodRed : ARTWORK.brightRed;
  if (color === "Black") return ARTWORK.black;
  return null;
}

// ---------- the parish's own sets ----------
// Made in ⚙ Settings → Background sets… (src-tauri/src/bgsets.rs): a
// folder of pictures in the parish library, named by the place each is for,
// used for the colours and seasons the set names, or for a service that
// chooses it. A place a set has no picture for falls back to the built-in
// set (or the drawn design).

const T = typeof window !== "undefined" ? window.__TAURI__ : null;
let parishSets = [];
const artworkListeners = new Set();

/** Calls `cb` when the parish's sets change (a window then draws again). */
export function onArtworkChange(cb) {
  artworkListeners.add(cb);
  return () => artworkListeners.delete(cb);
}

/** The parish's sets, as background_sets gives them. */
export const parishBackgroundSets = () => parishSets;

// A picture replaced under the same name is shown anew (the asset protocol
// ignores the query).
let loads = 0;
export const setFileUrl = (path) => `${T?.core?.convertFileSrc ? T.core.convertFileSrc(path) : path}?v=${loads}`;
const fileUrl = setFileUrl;

/** A parish set as artwork, by the same names as the built-in sets. */
function parishArtwork(s) {
  const out = {};
  for (const [role, path] of Object.entries(s.files ?? {})) out[role === "lower-third-frame" ? "frame" : role] = fileUrl(path);
  if (s.dark_text) out.lowerThirdText = "dark";
  return out;
}

async function loadParishSets() {
  if (!T?.core?.invoke) return;
  try {
    loads += 1;
    parishSets = (await T.core.invoke("background_sets")) ?? [];
  } catch {
    parishSets = [];
  }
  artworkListeners.forEach((cb) => cb());
}
if (T?.event?.listen) {
  loadParishSets();
  // Changed here, arrived from another computer, or another library folder.
  for (const ev of ["episco://backgrounds", "episco://library", "episco://storage"]) T.event.listen(ev, () => loadParishSets());
}

/** The parish set for a colour and season: the service's choice (`chosen`,
 *  a set's id), else the set naming both the colour and the season, then
 *  one naming either. A set naming neither is used only when chosen. */
function parishSetFor(color, season, chosen) {
  if (chosen) {
    const s = parishSets.find((x) => x.id === chosen);
    if (s) return s;
  }
  let best = null;
  let bestScore = 0;
  for (const s of parishSets) {
    const colors = s.colors ?? [];
    const seasons = s.seasons ?? [];
    if (!colors.length && !seasons.length) continue;
    if (colors.length && !colors.includes(color)) continue;
    if (seasons.length && !seasons.includes(season)) continue;
    const score = (colors.length ? 1 : 0) + (seasons.length ? 1 : 0);
    if (score > bestScore) [best, bestScore] = [s, score];
  }
  return best;
}

/** One place's artwork: the parish set's picture, else the built-in set's. */
function artworkFor(design, color, season, chosen) {
  const own = parishSetFor(color, season, chosen);
  if (own) {
    const art = parishArtwork(own);
    if (art[design]) return art[design];
    // A set without charcoal glass uses its coloured glass, as Advent's does.
    if (design === "glass-charcoal" && art["glass-dark"]) return art["glass-dark"];
  }
  return artworkSet(color, season)?.[design] ?? null;
}

/** Parish artwork for a design in a colour (and season), if there is any.
 *  `chosen`: the parish set the service uses, if it chose one. */
export function artworkUrl(design, color, season, chosen = null) {
  return artworkFor(design, color, season, chosen);
}

/** The lower-third box (cut out of the artwork) for a colour and season;
 *  the green set's where there is none. */
export function lowerThirdFrame(color, season, chosen = null) {
  return artworkFor("frame", color, season, chosen) ?? ARTWORK.green.frame;
}

/** The text colour a set's lower-third box needs ("dark" on a light box). */
export function lowerThirdText(color, season, chosen = null) {
  const own = parishSetFor(color, season, chosen);
  if (own?.files?.["lower-third-frame"] || own?.files?.["lower-third"]) return own.dark_text ? "dark" : null;
  return artworkSet(color, season)?.lowerThirdText ?? null;
}

/** Paper (old, or heavy) for a reading's text, the same in every colour and season:
 *  full screen (sanctuary), and across the lower third with the rest
 *  transparent, drawn over the key colour (stream). */
const PAPER = {
  paper: "/backgrounds/paper/paper.webp",
  "paper-bar": "/backgrounds/paper/paper-bar.webp",
  "heavy-paper": "/backgrounds/paper/heavy-paper.webp",
  "heavy-paper-bar": "/backgrounds/paper/heavy-paper-bar.webp",
};

/** Drawn over the stream's key colour (transparent above the paper). */
export const OVER_KEY = new Set(["builtin:paper-bar", "builtin:heavy-paper-bar"]);

/** URL for a built-in background in a liturgical colour, or null. */
export function builtinUrl(name, color, season, chosen = null) {
  const id = name.replace(/^builtin:/, "");
  if (PAPER[id]) return PAPER[id];
  const art = artworkUrl(id, color, season, chosen);
  if (art) return art;
  const design = DESIGNS[id];
  if (!design) return null;
  const c = BASE[color] ?? BASE.Green;
  const key = `${name}|${color}`;
  if (!cache.has(key)) {
    const out = [];
    design(out, rng(key), c);
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none">${out.join("")}</svg>`;
    cache.set(key, `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`);
  }
  return cache.get(key);
}

/** The overlay's panel for each layout: the text area of the layout's own
 *  design (render.js puts the text in the same place), with the rest left
 *  to the key colour, so the camera shows around it. */
export const OVERLAY = "builtin:overlay";
const OVERLAY_PANELS = {
  left_panel: [0, 0, 893, H],
  left_panel_wide: [0, 0, 1048, H],
  bottom_bar: [0, 656, W, 368],
  info_bar: [182, 868, 1556, 212],
  lower_third: [61, 842, 1261, 180],
  centered: [58, 58, W - 116, H - 116],
  lyrics: [58, 58, W - 116, H - 116],
};
const OVERLAY_BORDER = 8;

/** The overlay for a layout in a liturgical colour: the panel with a black
 *  border, transparent elsewhere (drawn over the key colour). For light
 *  text (`tone`) the panel is the colour; for dark text (hymns) it is the
 *  colour's light tint, as the hymn panel is. */
export function overlayUrl(layout, color, tone = "light") {
  const key = `overlay|${layout}|${color}|${tone}`;
  if (!cache.has(key)) {
    const c = BASE[color] ?? BASE.Green;
    // The colour is darker than the designs' panels, so the cream text reads
    // over any camera picture (at least 4.5:1 in every colour, White's too).
    const base = tone === "dark" ? c.light : mix(c.panel, "#000000", 0.35);
    const [x, y, w, h] = OVERLAY_PANELS[layout] ?? OVERLAY_PANELS.left_panel;
    const b = OVERLAY_BORDER;
    const o = [
      `<defs><linearGradient id="ov" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${mix(base, "#000000", 0.08)}"/><stop offset="1" stop-color="${mix(base, "#ffffff", 0.12)}"/></linearGradient></defs>`,
      // The border is drawn inside the panel's edges where it meets the
      // camera; at the screen's edges it is pushed off the screen.
      `<rect x="${x > 0 ? x + b / 2 : -b}" y="${y > 0 ? y + b / 2 : -b}" width="${(x + w < W ? x + w - b / 2 : W + b) - (x > 0 ? x + b / 2 : -b)}" height="${(y + h < H ? y + h - b / 2 : H + b) - (y > 0 ? y + b / 2 : -b)}" fill="url(#ov)" stroke="#000" stroke-width="${b}"/>`,
    ];
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}">${o.join("")}</svg>`;
    cache.set(key, `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`);
  }
  return cache.get(key);
}

/** The framed bar drawn over the key colour for built-in lower thirds. */
export function lowerThirdFrameUrl(color) {
  const key = `lt|${color}`;
  if (!cache.has(key)) {
    const c = BASE[color] ?? BASE.Green;
    const o = [];
    // Bar spans 1.5–70.4% x 74.8–97.5% y, as in the parish template.
    const x = 29, y = 810, w = 1325, h = 244;
    bricks(o, x, y, w, 32);
    bricks(o, x, y + h - 32, w, 32);
    bricks(o, x, y + 32, 32, h - 64, true);
    bricks(o, x + w - 32, y + 32, 32, h - 64, true);
    panel(o, "lt", x + 32, y + 32, w - 64, h - 64, c.panel);
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}">${o.join("")}</svg>`;
    cache.set(key, `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`);
  }
  return cache.get(key);
}
