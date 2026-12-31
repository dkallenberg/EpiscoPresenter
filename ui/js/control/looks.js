// Per-cue backgrounds and layouts ("looks") for each output, the background
// picker, and the service's settings.
//
// Layering mirrors episco_core::look: built-in default for the item type <
// service default for the type < the .ewm file's background (sanctuary) <
// the cue's own override. The editor edits the cue override; "Use for all"
// promotes it to the service default.

import { activeSlide } from "/js/bridge.js";
import { BUILTIN_LABELS, parishBackgroundSets } from "/js/backgrounds.js";
import { backgroundCss, mountStage, renderOutput } from "/js/render.js";
import { saveAsTemplate } from "/js/control/home.js";
import { parseDeck } from "/js/deck.js";
import { app, call, el, tabbed, titleCase, toast, helpLink } from "/js/control/util.js";
import { EUCHARISTIC_PRAYERS, PRAYERS_FORMS, currentChoices, parishTexts, riteOf } from "/js/control/parish-texts.js";
import { checkPrayerList } from "/js/control/prayerlist.js";
import { backPageSetting, showServiceTab } from "/js/control/bulletin.js";
import { coverFields } from "/js/control/cover.js";

export const OUTPUTS = [
  ["sanctuary", "Sanctuary"],
  ["stream", "Live Stream"],
];

const LAYOUT_LABELS = {
  centered: "Centered (glass frame)",
  lyrics: "Lyrics on black",
  left_panel: "Left panel",
  left_panel_wide: "Left panel, wide (hymns)",
  bottom_bar: "Bottom bar",
  lower_third: "Lower third (keyed)",
  info_bar: "Info bar (welcome window)",
};
const LAYOUT_BACKGROUND = {
  centered: "builtin:glass-light",
  lyrics: "builtin:lyrics",
  left_panel: "builtin:panel-dark",
  left_panel_wide: "builtin:panel-light",
  bottom_bar: "builtin:bar-bottom",
  lower_third: "key",
  info_bar: "builtin:window",
};
const TONE_LABELS = { dark: "Dark text", light: "Light text" };

/** The usual looks, by name: one choice instead of background, layout,
 *  text colour and fit (those stay under More…). */
const PRESETS = {
  sanctuary: [
    ["glass-light", "Stained glass, light (dark text)", { layout: "centered", background: "builtin:glass-light", tone: "dark" }],
    ["glass-colour", "Stained glass, colour (light text)", { layout: "centered", background: "builtin:glass-dark", tone: "light" }],
    ["glass-charcoal", "Stained glass, charcoal (light text)", { layout: "centered", background: "builtin:glass-charcoal", tone: "light" }],
    ["lyrics", "As hymn lyrics", { layout: "lyrics", background: "builtin:lyrics", tone: "light" }],
    ["paper", "Old paper (dark text)", { layout: "centered", background: "builtin:paper", tone: "dark" }],
    ["heavy-paper", "Heavy paper (dark text)", { layout: "centered", background: "builtin:heavy-paper", tone: "dark" }],
    ["camera", "Live camera: what the stream shows (no slide)", { background: "camera" }],
    ["blank", "Blank: a black screen", { blank: true }],
  ],
  stream: [
    ["left", "Text on the left, camera on the right", { layout: "left_panel", background: "builtin:panel-dark", tone: "light" }],
    ["left-wide", "Wide text on the left (hymns)", { layout: "left_panel_wide", background: "builtin:panel-light", tone: "dark" }],
    ["bar", "Bar across the bottom", { layout: "bottom_bar", background: "builtin:bar-bottom", tone: "light" }],
    ["paper-bar", "Old paper across the lower third", { layout: "bottom_bar", background: "builtin:paper-bar", tone: "dark" }],
    ["heavy-paper-bar", "Heavy paper across the lower third", { layout: "bottom_bar", background: "builtin:heavy-paper-bar", tone: "dark" }],
    ["lower-third", "Lower third over the camera", { layout: "lower_third", background: "key", tone: "light" }],
    ["overlay-left", "Overlay: text on the left over the camera", { layout: "left_panel", background: "builtin:overlay", tone: "light" }],
    ["overlay-left-wide", "Overlay: wide text on the left over the camera (hymns)", { layout: "left_panel_wide", background: "builtin:overlay", tone: "dark" }],
    ["overlay-bar", "Overlay: bar across the bottom over the camera", { layout: "bottom_bar", background: "builtin:overlay", tone: "light" }],
    ["full", "Full screen, as the sanctuary", { layout: "centered", background: "builtin:glass-dark", tone: "light" }],
    ["camera", "Camera only: nothing shown", { blank: true }],
  ],
};

/** The preset an item's own look is, "" for none (the usual), or "custom". */
function presetOf(output, own) {
  if (!Object.keys(own).length) return "";
  const same = (a, b) => Object.keys(a).length === Object.keys(b).length && Object.entries(a).every(([k, v]) => b[k] === v);
  return PRESETS[output].find(([, , look]) => same(look, own))?.[0] ?? "custom";
}
const FIT_LABELS = { fill: "Fill the screen (edges trimmed)", fit: "Whole picture (bars at the sides)", stretch: "Stretch to the screen" };

// ---------- layering (mirrors Look::layered / ResolvedLook::complete) ----------

const clean = (look) => Object.fromEntries(Object.entries(look ?? {}).filter(([, v]) => v != null && v !== ""));

export function layered(base, over) {
  const changed = over.layout != null && over.layout !== base.layout;
  return clean({
    background: over.background ?? (changed ? undefined : base.background),
    layout: over.layout ?? base.layout,
    tone: over.tone ?? (changed ? undefined : base.tone),
    fit: over.fit ?? base.fit,
    blank: over.blank ?? base.blank,
  });
}

export function complete(look) {
  const layout = look.layout ?? "centered";
  return {
    background: look.background ?? LAYOUT_BACKGROUND[layout],
    layout,
    tone: look.tone ?? (layout === "centered" ? "dark" : "light"),
    fit: look.fit ?? "fill",
    blank: look.blank ?? false,
  };
}

/** What the cue would look like on `output` without its own override. */
function inherited(cue, output) {
  const builtin = app.vocab.categories.find((c) => c.key === cue.category)?.defaults[output] ?? {};
  let look = layered(clean(builtin), clean(app.service?.looks?.[cue.category]?.[output]));
  const fileBg = cue.content.document?.meta.default_background;
  if (output === "sanctuary" && fileBg) look = layered(look, { background: fileBg });
  return complete(look);
}

const override = (cue, output) => clean(cue.overrides?.looks?.[output]);

export function backgroundName(value) {
  if (!value) return "—";
  return BUILTIN_LABELS[value] ?? value.split(/[\\/]/).pop().replace(/\.[a-z]+$/i, "");
}

async function setCueLook(cue, output, look) {
  await call("set_cue_look", { id: cue.id, output, look: clean(look) });
}

// ---------- the editor panel ----------

/** Two cards (sanctuary, stream) for the selected cue, in a section that
 *  starts closed (the words come first) and stays as the operator left it. */
let panelOpen = false;

/** The cards inside the Slides section (to refresh it in place). */
export function lookCards(cue) {
  return OUTPUTS.map(([output, label]) => lookCard(cue, output, label));
}

export function lookPanel(cue) {
  // Closed, the cards (and their slide previews) are only made when opened.
  const open = panelOpen;
  const panel = el("div.look-panel", {}, open ? OUTPUTS.map(([output, label]) => lookCard(cue, output, label)) : []);
  return el(
    "details.section.slides-card",
    {
      open,
      dataset: { cue: cue.id },
      ontoggle: (e) => {
        panelOpen = e.target.open;
        // The item as it is now (it may have changed since this was made).
        const now = app.service?.cues.find((x) => x.id === cue.id) ?? cue;
        if (panelOpen && !panel.children.length) panel.replaceChildren(...lookCards(now));
      },
    },
    el(
      "summary",
      {},
      "Appearance",
      // A glance at both screens' backgrounds while closed.
      OUTPUTS.map(([output, label]) =>
        el("span.look-chip", { title: `${label}: ${lookName(cue, output)}`, style: { background: backgroundCss(app.service, cue, cue[output].background, "fill", cue[output].layout, cue[output].tone) } }),
      ),
      el("span.muted.small", {}, ` Sanctuary: ${lookName(cue, "sanctuary")} · Live stream: ${lookName(cue, "stream")}`),
    ),
    panel,
  );
}

/** Each card's More… stays open once opened (the cards redraw on changes). */
const moreOpen = { sanctuary: false, stream: false };

/** The name of the look an item has on a screen. */
function lookName(cue, output) {
  const own = override(cue, output);
  const p = presetOf(output, own);
  if (p === "") return "as usual";
  return PRESETS[output].find(([k]) => k === p)?.[1].replace(/ \(.*\)$/, "").replace(/:.*$/, "") ?? "custom";
}

function lookCard(cue, output, label) {
  const own = override(cue, output);
  const inh = inherited(cue, output);
  const eff = cue[output];
  // What "Auto" means for a field: the value it resolves to given this cue's
  // other settings (e.g. choosing Lower third makes the auto background the
  // key colour, not the type's bottom-bar artwork).
  const auto = (field) => complete(layered(inh, clean({ ...own, [field]: undefined })))[field];
  const ro = app.readonly;

  const preview = el("div.look-preview");
  queueMicrotask(() => {
    const stage = mountStage(preview);
    const live = app.state.active;
    const ci = app.service.cues.findIndex((c) => c.id === cue.id);
    const slide = live?.cue === ci ? live.slide : 0;
    const snap = { ...app.snap, state: { revision: 0 } };
    renderOutput(stage, snap, activeSlide({ ...snap, state: { active: { cue: ci, slide } } }), output);
  });

  const set = (field, value) => setCueLook(cue, output, { ...own, [field]: value || undefined });
  const select = (field, labels) =>
    el(
      "select",
      { disabled: ro, onchange: (e) => set(field, e.target.value), className: own[field] ? "overridden" : "" },
      el("option", { value: "", selected: !own[field] }, `Auto · ${labels[auto(field)] ?? auto(field)}`),
      Object.entries(labels).map(([v, l]) => el("option", { value: v, selected: own[field] === v }, l)),
    );

  const bgButton = el(
    "button.bg-button" + (own.background ? ".overridden" : ""),
    { disabled: ro, title: eff.background, onclick: (e) => openPicker(e.currentTarget, cue, output, own, auto("background"), eff.layout, eff.tone) },
    el("span.bg-thumb", { style: { background: backgroundCss(app.service, cue, eff.background, "fill", eff.layout, eff.tone) } }),
    el("span.bg-name", {}, own.background ? backgroundName(eff.background) : `Auto · ${backgroundName(auto("background"))}`),
    el("span.muted", {}, "▾"),
  );

  const anyOwn = Object.keys(own).length > 0;
  const typeName = titleCase(cue.category);
  const current = presetOf(output, own);
  const look = el(
    "select.look-select",
    {
      disabled: ro,
      onchange: (e) => {
        const v = e.target.value;
        if (v === "custom") return;
        const preset = PRESETS[output].find(([k]) => k === v)?.[2] ?? {};
        setCueLook(cue, output, { ...preset });
      },
    },
    el("option", { value: "", selected: current === "" }, `As usual for ${typeName} items`),
    PRESETS[output].map(([k, l]) => el("option", { value: k, selected: current === k }, l)),
    current === "custom" ? el("option", { value: "custom", selected: true }, "Your own (see More…)") : null,
  );
  return el(
    "div.look-card",
    {},
    el(
      "div.look-head",
      {},
      el("strong", {}, label),
      anyOwn ? el("span.badge.own", { title: "This item has its own look" }, "changed") : null,
    ),
    preview,
    el("label.field", {}, el("span", {}, "Look"), look),
    el(
      "details.look-more",
      { open: moreOpen[output] || current === "custom", ontoggle: (e) => (moreOpen[output] = e.target.open) },
      el("summary", {}, "More…"),
    el("label.field", {}, el("span", {}, "Background"), bgButton),
    el("div.look-row", {},
      el("label.field", {}, el("span", {}, "Where the text goes"), select("layout", LAYOUT_LABELS)),
      el("label.field", {}, el("span", {}, "Text colour"), select("tone", TONE_LABELS)),
      el("label.field", {}, el("span", {}, "Picture size"), select("fit", FIT_LABELS)),
    ),
    el(
      "label.toggle.blank-toggle",
      { title: output === "sanctuary" ? "Black screen for this item; the stream is not affected" : "Only the camera (key colour) for this item; the sanctuary is not affected" },
      el("input", {
        type: "checkbox",
        checked: Boolean(eff.blank),
        disabled: ro,
        onchange: (e) => set("blank", e.target.checked ? true : undefined),
      }),
      output === "sanctuary" ? "Blank on the sanctuary screen" : "Camera only on the stream (nothing shown)",
    ),
    ro
      ? null
      : el(
          "div.look-actions",
          {},
          el(
            "button.small",
            {
              disabled: !anyOwn,
              title: `Make this look the default for every ${typeName} item in the service`,
              onclick: () => promote(cue, output, own),
            },
            `Use for all ${typeName} items`,
          ),
          el("button.small", { disabled: !anyOwn, onclick: () => setCueLook(cue, output, {}) }, "Reset"),
        ),
    ),
  );
}

async function promote(cue, output, own) {
  const current = clean(app.service.looks?.[cue.category]?.[output]);
  await call("set_default_look", { category: cue.category, output, look: { ...current, ...own } });
  await setCueLook(cue, output, {});
  toast(`Now the ${output} default for all ${titleCase(cue.category)} items`);
}

// ---------- background picker ----------

let openPopover = null;
function closePicker() {
  openPopover?.remove();
  openPopover = null;
}
document.addEventListener("mousedown", (e) => {
  if (openPopover && !openPopover.contains(e.target) && !e.target.closest(".bg-button")) closePicker();
});
document.addEventListener("keydown", (e) => e.key === "Escape" && closePicker());

async function openPicker(anchor, cue, output, own, autoBackground, layout = null, tone = "light") {
  closePicker();
  const choose = async (value) => {
    closePicker();
    await setCueLook(cue, output, { ...own, background: value || undefined });
  };
  const tile = (value, name, current) =>
    el(
      "button.bg-tile" + (current ? ".current" : ""),
      { title: value ?? "", onclick: () => choose(value) },
      el("span.bg-thumb", { style: { background: backgroundCss(app.service, cue, value ?? autoBackground, "fill", layout, tone) } }),
      el("span.bg-tile-name", {}, name),
    );

  // The live camera is for the sanctuary: the stream has it from the switcher.
  // The overlay is keyed, so it is for the stream only.
  const builtins = [...app.vocab.builtin_backgrounds.filter((b) => output === "stream" || b !== "builtin:overlay"), "key", ...(output === "sanctuary" ? ["camera"] : []), "#000000"];
  const pop = el(
    "div.bg-picker",
    {},
    el("div.picker-title", {}, `${output === "sanctuary" ? "Sanctuary" : "Stream"} background · ${cue.title}`),
    el("div.bg-grid", {}, tile(null, `Auto · ${backgroundName(autoBackground)}`, !own.background)),
    el("div.picker-sub", {}, "Built-in (drawn in the liturgical colour)"),
    el("div.bg-grid", {}, builtins.map((b) => tile(b, BUILTIN_LABELS[b] ?? b, own.background === b))),
    el("div.picker-sub", {}, "Library"),
    el("div#bg-library.bg-grid", {}, el("span.muted.small", {}, "Loading…")),
    el(
      "div.picker-actions",
      {},
      el("button.small", { onclick: async () => { const v = await call("pick_background"); if (v) choose(v); } }, "Choose image file…"),
      el("button.small", {
        onclick: async () => {
          const added = await call("import_backgrounds");
          if (added?.length) choose(added[0].value);
        },
      }, "Import to library…"),
    ),
  );
  document.body.append(pop);
  openPopover = pop;
  const r = anchor.getBoundingClientRect();
  pop.style.left = `${Math.max(8, Math.min(r.left, innerWidth - pop.offsetWidth - 8))}px`;
  pop.style.top = `${Math.min(r.bottom + 4, innerHeight - pop.offsetHeight - 8)}px`;

  const files = (await call("list_backgrounds")) ?? [];
  const lib = pop.querySelector("#bg-library");
  if (!lib) return;
  lib.replaceChildren(
    ...(files.length
      ? files.map((f) => tile(f.value, f.name, own.background === f.value))
      : [el("span.muted.small", {}, "No images yet. Import your slide backgrounds (PNG/JPG) to reuse them across services.")]),
  );
}

// ---------- service settings ----------

const KEYS = [
  ["#0000ff", "Blue (#0000FF)"],
  ["#00ff00", "Green (#00FF00)"],
  ["transparent", "Transparent (alpha)"],
];

const SETTINGS_SECTIONS = [["service", "Day"], ["texts", "Texts"], ["music", "Music"], ["bulletin", "Cover and back page"], ["screens", "Slides and screens"]];

/** What the open service's settings show, by control. */
function settingsNow(s) {
  const key = s.stream_key ?? app.vocab.default_key_color;
  const known = KEYS.some(([k]) => k === key);
  return {
    title: s.title ?? "",
    date: s.date ?? "",
    season: s.season ?? "",
    color: s.color && s.color !== seasonColor(s.season) ? s.color : "",
    bishop: Boolean(s.bishop),
    deacon: !s.no_deacon,
    rite: s.rite ?? "II",
    track: String(s.track ?? 1),
    bible: s.bible ?? "NRSVue",
    preface: s.preface ?? "",
    preludeTitle: s.prelude?.title ?? "",
    preludeComposer: s.prelude?.composer ?? "",
    postludeTitle: s.postlude?.title ?? "",
    postludeComposer: s.postlude?.composer ?? "",
    deck: s.announcements_deck ?? "",
    deckSlides: String(s.deck_slides ?? ""),
    key: known ? key : "custom",
    customKey: known ? "" : key,
    bgset: s.background_set ?? "",
  };
}

/** The same, as `set_service_details` takes it. */
const settingsDetails = (x) => ({
  title: x.title,
  date: x.date || null,
  season: x.season || null,
  color: x.color || null,
  announcements_deck: x.deck.trim() || null,
  deck_slides: Number(x.deckSlides) > 0 ? Number(x.deckSlides) : null,
  stream_key: (x.key === "custom" ? x.customKey.trim() : x.key) || null,
  rite: x.rite,
  track: Number(x.track),
  bible: x.bible,
  prelude: { title: x.preludeTitle, composer: x.preludeComposer },
  postlude: { title: x.postludeTitle, composer: x.postludeComposer },
  preface: x.preface || null,
});

/** The controls of the service's settings (`f`), laid out in `sections`
 *  ({key: [nodes]}, but for "bulletin", the cover's and back page's), for
 *  the window and the Bulletin's Service tab. `fill()` shows the open
 *  service's; `keep` has what is saved by a command of its own. */
function settingsFields() {
  const v = app.vocab;
  const options = (list) => list.map(([value, label]) => el("option", { value }, label));
  const f = {
    title: el("input"),
    preludeTitle: el("input", { placeholder: "e.g. Adagio" }),
    preludeComposer: el("input", { placeholder: "e.g. Johann Sebastian Bach, arr. by Homer Whitfield" }),
    postludeTitle: el("input", { placeholder: "e.g. Toccata (Symphony No. 5)" }),
    postludeComposer: el("input", { placeholder: "e.g. Charles-Marie Widor" }),
    date: el("input", { type: "date" }),
    season: el("select", {}, options([["", "—"], ...v.seasons.map((x) => [x.key, x.label])])),
    color: el("select", {}, options([["", "Auto (from season)"], ...v.colors.map((x) => [x.key, x.key])])),
    deck: el("input", { placeholder: "Paste the Google Slides link (Share → Copy link)" }),
    deckSlides: el("input", { type: "number", min: 0, step: 1, placeholder: "e.g. 8" }),
    key: el("select", {}, options([...KEYS, ["custom", "Custom…"]])),
    customKey: el("input", { placeholder: "#rrggbb" }),
    // The parish's background sets (⚙ Settings → Background sets…).
    bgset: el("select", { title: "The pictures behind the slides. Automatic follows the colour and season; a parish set can be chosen for this service" }),
    rite: el("select", {}, options([["II", "Rite II (contemporary)"], ["I", "Rite I (traditional)"]])),
    track: el("select", {}, options([["1", "Track 1"], ["2", "Track 2"]])),
    bible: el("select", {}, options([["NRSVue", "NRSVue (Updated Edition)"], ["NRSV", "NRSV"]])),
    preface: el("select", { title: "Said in Eucharistic Prayers A and B (Rite I: Prayers I and II) where the rubric calls for it" }),
    prayers: el("select", {}),
    eucharistic: el("select", {}),
    bishop: el("input", { type: "checkbox" }),
    deacon: el("input", { type: "checkbox" }),
    baptismal: el("select", {}, options([["", "Choose…"], ["baptism", "Holy Baptism"], ["renewal", "Renewal of Baptismal Vows"], ["confirmation", "Confirmation, Reception, Reaffirmation"]])),
  };
  const addBaptismal = async () => {
    const v = f.baptismal.value;
    if (!v) return toast("Choose what to add.", "warn");
    const ok = await call("service_add_baptismal", {
      baptismal: v === "confirmation" ? null : v,
      confirmation: v === "confirmation",
    });
    if (ok !== undefined) {
      if (v === "confirmation") f.bishop.checked = true;
      toast(v === "baptism" ? "Holy Baptism added in place of the Creed" : v === "renewal" ? "Renewal of Baptismal Vows added in place of the Creed" : "Confirmation added, with the bishop presiding");
    }
  };
  // The Prayers of the People and the Eucharistic Prayer the service has:
  // the Prayer Book's or the parish's own (for the service's rite).
  let current = { prayers: "", eucharistic: "" };
  const fillTexts = async () => {
    const texts = await parishTexts(riteOf(app.service));
    const s = app.service;
    if (!s) return;
    current = currentChoices(s, texts);
    const group = (label, list, chosen) =>
      list.length ? el("optgroup", { label }, list.map(([v, l]) => el("option", { value: v, selected: v === chosen }, l))) : "";
    const forms = PRAYERS_FORMS.filter(([v]) => (riteOf(s) === "I" ? true : v !== "rite1"));
    f.prayers.replaceChildren(
      ...(current.prayers ? [] : [el("option", { value: "", selected: true }, current.hasPrayers ? "As it is" : "None in this service")]),
      ...forms.map(([v, l]) => el("option", { value: v, selected: v === current.prayers }, l)),
      group("The parish's own", texts.prayers, current.prayers),
    );
    f.prayers.disabled = !current.hasPrayers;
    f.eucharistic.replaceChildren(
      el("option", { value: "", selected: !current.eucharistic }, "Dialogue and Sanctus only"),
      ...EUCHARISTIC_PRAYERS[riteOf(s)].map(([v, l]) => el("option", { value: v, selected: v === current.eucharistic }, l)),
      group("The parish's own", texts.eucharistic, current.eucharistic),
    );
    f.eucharistic.disabled = !current.hasThanksgiving;
  };
  const deckNote = el("p.small.deck-note");
  const checkDeck = () => {
    const v = f.deck.value.trim();
    const d = parseDeck(v);
    deckNote.className = `small deck-note ${!v ? "muted" : d ? "ok" : "warn-note"}`;
    deckNote.textContent = !v
      ? "Plays before the service (sanctuary) and for Announcements items. Share the deck as “Anyone with the link can view”."
      : d
        ? `✓ Google Slides deck found. It must be shared as “Anyone with the link can view” (or File → Share → Publish to web) for the screens to show it.`
        : "This doesn't look like a Google Slides link (docs.google.com/presentation/…).";
  };
  f.deck.addEventListener("input", checkDeck);
  const refreshDeck = async () => {
    const url = f.deck.value.trim();
    if (!parseDeck(url)) return toast("Paste the Google Slides link first.", "warn");
    const file = await call("deck_fetch", { url, refresh: true });
    if (file) toast("Slides downloaded");
    else if (file === null) toast("This kind of link (Publish to web) can't be downloaded: use the deck's sharing link instead.", "warn");
  };
  const checkKey = () => (f.customKey.hidden = f.key.value !== "custom");
  f.key.addEventListener("change", checkKey);

  const read = (name) => (f[name].type === "checkbox" ? f[name].checked : f[name].value);
  let shown = {}; // each control's value as last filled in
  const forget = () => (shown = {});
  const fill = () => {
    const s = app.service;
    if (!s) return;
    const now = settingsNow(s);
    const sets = parishBackgroundSets().map((x) => [x.id, x.name]);
    if (now.bgset && !sets.some(([id]) => id === now.bgset)) sets.push([now.bgset, "A set no longer in the library"]);
    f.bgset.replaceChildren(...options([["", "Automatic (by colour and season)"], ...sets]));
    f.preface.replaceChildren(
      ...options([
        ["", `As appointed for the day${!s.preface ? (s.preface_used ? ` (${s.preface_used})` : " (none)") : ""}`],
        ...(v.prefaces ?? []).map((name) => [name, name]),
        ["none", "Leave out"],
      ]),
    );
    for (const [name, value] of Object.entries(now)) {
      const input = f[name];
      // Not over what is being typed.
      const typing = input === document.activeElement && input.tagName === "INPUT" && name in shown && read(name) !== shown[name];
      if (typing && read(name) !== value) continue;
      // (A custom colour chosen, and not typed yet.)
      if (name === "key" && input.value === "custom" && f.customKey === document.activeElement) continue;
      if (input.type === "checkbox") input.checked = value;
      else if (input.value !== value) input.value = value;
      shown[name] = value;
    }
    checkKey();
    checkDeck();
    return fillTexts();
  };

  // Each gives undefined if refused (call says why).
  const keep = {
    bgset: () => call("set_service_background_set", { id: f.bgset.value || null }),
    prayers: async () => {
      if (!f.prayers.value || f.prayers.value === current.prayers) return null;
      const done = await call("service_set_prayers", { choice: f.prayers.value });
      if (done !== undefined) toast("The Prayers of the People are changed");
      return done;
    },
    eucharistic: async () => {
      if (f.eucharistic.disabled || f.eucharistic.value === current.eucharistic) return null;
      const done = await call("service_set_eucharistic_prayer", { choice: f.eucharistic.value || null });
      if (done !== undefined) toast(f.eucharistic.value ? "The Eucharistic Prayer is changed" : "The dialogue and the Sanctus are back in place of the prayer");
      return done;
    },
    bishop: async () => {
      const added = await call("set_service_bishop", { bishop: f.bishop.checked });
      if (added) toast("The Bishop's Blessing was added before the dismissal");
      return added;
    },
    deacon: () => call("set_service_deacon", { deacon: f.deacon.checked }),
  };

  // (`more`: said only where there is room, in the window.)
  const row = (label, input, more) => el("label.field", {}, el("span", {}, label, more ? el("span.more", {}, ` ${more}`) : null), input);
  const check = (input, title, label, more) => el("label.field.check", { title }, input, el("span", {}, label, el("span.more", {}, ` ${more}`)));
  const sections = {
    service: [
      row("Title", f.title),
      el("div.look-row.pairs", {}, row("Date", f.date), row("Season", f.season), row("Colour", f.color)),
      check(f.bishop, "The Celebrant's and Priest's parts are labelled Bishop on the slides, bulletin and script", "A bishop presides", "(labels the Celebrant's parts “Bishop” and adds the Bishop's Blessing)"),
      check(f.deacon, "With no deacon, a priest says the Deacon's parts: they are labelled Priest on the slides, bulletin and script", "A deacon is serving", "(if not, the Deacon's parts are labelled “Priest”)"),
    ],
    texts: [
      el("div.look-row.pairs", {}, row("Rite", f.rite), row("Bible", f.bible, "for reading texts"), row("Readings", f.track, "(after Pentecost)")),
      el("p.muted.small", {}, "The rite and track apply to texts added from now on (Library → Propers…, new items)."),
      el("div.look-row", {}, row("Prayers of the People", f.prayers), row("Eucharistic Prayer", f.eucharistic)),
      app.mode === "planner"
        ? el("p.muted.small", {}, "The names read in the Prayers of the People: ", el("button.link.small", { type: "button", onclick: () => checkPrayerList() }, "Names…"))
        : null,
      row("Proper Preface", f.preface, "(Eucharistic Prayers A, B, I and II, and the parish's own)"),
      el(
        "div.settings-rites",
        {},
        row("Add to this service", f.baptismal),
        el("button.small", { type: "button", onclick: addBaptismal, title: "Added in place of the Creed, with the Prayer Book's changes to the order" }, "Add"),
      ),
    ],
    music: [
      el("div.look-row", {}, row("Prelude", f.preludeTitle), row("Composer (and arranger)", f.preludeComposer)),
      el("p.muted.small", {}, "Shown on the live stream's welcome before the service, and at the top of the bulletin."),
      el("div.look-row", {}, row("Postlude", f.postludeTitle), row("Composer (and arranger)", f.postludeComposer)),
      el("p.muted.small", {}, "The last line of the bulletin (not on the live stream). To shorten either in the bulletin or leave it out, click its line in the Bulletin tab."),
    ],
    screens: [
      row("Announcements deck", f.deck, "(Google Slides link)"),
      deckNote,
      el(
        "div.look-row",
        {},
        row("Slides in the deck", f.deckSlides),
        el("div.deck-refresh", {}, el("button.small", { type: "button", onclick: refreshDeck, title: "Download the deck again after changing it in Google Slides" }, "↻ Refresh slides")),
        el("p.muted.small.deck-help", {}, "Found automatically when the deck downloads. A single-pass Announcements item steps through every slide; click any slide to show it."),
      ),
      el("div.look-row", {}, row("Stream key colour (lower thirds)", f.key), row("Custom colour", f.customKey)),
      el("div.look-row", {}, row("Background set", f.bgset)),
    ],
  };
  return { f, read, fill, forget, keep, sections };
}

/** Service settings, at `tab`: "service", "texts", "music", "bulletin" or
 *  "screens". In EpiscoBulletin, the Service tab beside the bulletin; in
 *  EpiscoPresenter, a window, where one Save keeps what changed on all. */
export async function openServiceSettings(tab = "service") {
  if (!app.service) return;
  if (app.mode === "planner") return showServiceTab(tab);
  const cover = await coverFields();
  if (!app.service || !cover) return;
  const { f, read, fill, keep, sections } = settingsFields();
  fill();
  const backPage = backPageSetting();
  const close = () => (backPage.dispose(), overlay.remove());
  const save = async () => {
    const all = Object.fromEntries(Object.keys(settingsNow(app.service)).map((name) => [name, read(name)]));
    if ((await call("set_service_details", { details: settingsDetails(all) })) === undefined) return;
    if (f.bgset.value !== (app.service?.background_set ?? "")) await keep.bgset();
    await keep.prayers();
    await keep.eucharistic();
    if (f.bishop.checked !== Boolean(app.service?.bishop)) await keep.bishop();
    if (f.deacon.checked === Boolean(app.service?.no_deacon)) await keep.deacon();
    // Refused (the message says why): stay open.
    if (!(await cover.save())) return;
    close();
  };
  sections.texts.push(el("p.muted.small", {}, "Add changes the service at once, without Save; Undo puts it back."));
  sections.bulletin = [...cover.nodes, backPage.node, el("p.muted.small", {}, "The back page changes at once, without Save; Undo puts it back.")];
  const panes = SETTINGS_SECTIONS.map(([key, label]) => [key, label, el("div.settings-pane", {}, sections[key])]);
  const tabs = tabbed(panes, tab);
  const overlay = el(
    "div.modal-overlay",
    { onmousedown: (e) => e.target === overlay && close() },
    el(
      "div.modal",
      {},
      el("h3", {}, "Service settings", helpLink("Planning-Services")),
      tabs.bar,
      el("div.settings-panes", {}, panes.map(([, , pane]) => pane)),
      el(
        "div.modal-actions",
        {},
        el("button", { title: "Save this service's order (without its readings) as a named template for new services", onclick: () => { close(); saveAsTemplate(); } }, "Save order as template…"),
        el("span.spacer"),
        el("button", { onclick: close }, "Cancel"),
        el("button.primary", { onclick: save }, "Save"),
      ),
    ),
  );
  document.body.append(overlay);
  overlay.querySelector(".settings-pane:not([hidden])").querySelector("input, select").focus();
}

/** The Service tab beside the bulletin (`panel`): the service's settings in
 *  sections that fold, each kept as it is changed. `show(service, parish)`
 *  fills them in; `open(section)` opens one. */
export function serviceSettings() {
  const nothing = el("p.muted.small", {}, "Open or start a service to see its settings.");
  const all = el("fieldset.service-sections", { hidden: true });
  const panel = el("div.service-panel", {}, nothing, all);
  const folds = {};
  let fields = null;
  let cover = null;
  let backPage = null;
  const coverBox = el("div.settings-pane");
  let saving = 0;
  let of; // the service shown, by its file

  const kept = async (save) => {
    saving++;
    try {
      await save();
    } finally {
      saving--;
    }
    // As the service has it: what was refused goes back.
    setTimeout(fill, 400);
  };
  const saveOne = (name) => {
    const { f, read, keep } = fields;
    if (keep[name]) return kept(keep[name]);
    if (name === "deck") return kept(() => call("set_announcements_deck", { url: f.deck.value.trim() || null }));
    const music = /^(prelude|postlude)/.exec(name)?.[1];
    if (music) return kept(() => call(`set_${music}`, { title: f[`${music}Title`].value, composer: f[`${music}Composer`].value, bulletin: null }));
    const now = settingsNow(app.service);
    if (name === "customKey" || name === "key") {
      now.key = f.key.value;
      now.customKey = f.customKey.value;
      // Custom…: once its colour is typed.
      if (now.key === "custom" && !now.customKey.trim()) return f.customKey.focus();
    } else now[name] = read(name);
    return kept(() => call("set_service_details", { details: settingsDetails(now) }));
  };
  const build = () => {
    fields = settingsFields();
    backPage = backPageSetting();
    const { f, sections } = fields;
    for (const [name, input] of Object.entries(f)) {
      if (name === "baptismal" || name === "date") continue;
      input.addEventListener("change", () => saveOne(name));
    }
    // A date changes with each figure typed: kept once the typing stops, and
    // not half typed (no year yet, or 0202).
    let typed = null;
    const keepDate = (left = false) => {
      clearTimeout(typed);
      typed = null;
      const { value, validity } = f.date;
      const whole = value ? Number(value.slice(0, 4)) >= 1900 : left && !validity.badInput;
      if (whole && value !== (app.service?.date ?? "")) saveOne("date");
      else if (left && !saving) fill();
    };
    f.date.addEventListener("change", () => {
      clearTimeout(typed);
      const path = app.service?.plan_path;
      typed = setTimeout(() => app.service?.plan_path === path && keepDate(), 700);
    });
    f.date.addEventListener("blur", () => keepDate(true));
    sections.bulletin = [coverBox, backPage.node];
    all.replaceChildren(
      ...SETTINGS_SECTIONS.map(([key, label]) => {
        const sum = el("small");
        const fold = el("details", { open: key === "service" }, el("summary", {}, label, sum), el("div.settings-pane", {}, sections[key]));
        folds[key] = { fold, sum };
        return fold;
      }),
      el("button.small", { type: "button", title: "Save this service's order (without its readings) as a named template for new services", onclick: () => saveAsTemplate() }, "Save order as template…"),
    );
  };
  /** What each section says while it is closed. */
  const sums = () => {
    const s = app.service;
    const { f } = fields;
    const picked = (select) => select.selectedOptions[0]?.textContent ?? "";
    const day = s.date ? new Date(`${s.date}T12:00`).toLocaleDateString(undefined, { month: "short", day: "numeric" }) : "No date";
    const text = {
      service: [day, s.color].filter(Boolean).join(" · "),
      texts: `Rite ${riteOf(s)}${f.eucharistic.value ? ` · ${picked(f.eucharistic)}` : ""}`,
      music: [s.prelude?.title, s.postlude?.title].filter(Boolean).join(" · ") || "Not named yet",
      bulletin: s.cover_image ? "Its own picture" : "",
      screens: s.announcements_deck ? (s.deck_slides ? `${s.deck_slides} slides` : "Deck added") : "No deck",
    };
    for (const [key, { sum }] of Object.entries(folds)) sum.textContent = text[key];
  };
  const fill = async () => {
    if (!app.service || !fields || saving) return;
    await fields.fill();
    if (app.service) sums();
  };
  return {
    panel,
    async show(service, parish) {
      nothing.hidden = Boolean(service);
      all.hidden = !service;
      if (!service) return;
      if (!fields) build();
      all.disabled = app.readonly;
      // Another service: nothing half typed goes over to it.
      const path = service.plan_path ?? null;
      const another = of !== path;
      if (another) fields.forget();
      of = path;
      backPage.usual(parish);
      await fill();
      if (saving || (!another && cover?.current(service, parish))) return;
      cover = await coverFields(() => kept(() => cover.save()));
      if (cover) coverBox.replaceChildren(...cover.nodes);
    },
    open(key) {
      const { fold } = folds[key] ?? {};
      if (!fold) return;
      fold.open = true;
      fold.scrollIntoView({ block: "start" });
      fold.querySelector("summary").focus({ preventScroll: true });
    },
  };
}

function seasonColor(season) {
  return { Advent: "Blue", Christmas: "White", Epiphany: "Green", Lent: "Violet", HolyWeek: "Red", Easter: "White", Pentecost: "Green" }[season];
}
