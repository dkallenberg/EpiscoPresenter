// ⚙ Settings → Background sets…: the parish's own sets of background
// pictures (src-tauri/src/bgsets.rs), a picture for each place a background
// is used. A set is used for the colours and seasons it names, or by a
// service that chooses it (Service settings → Slides and screens → Background set).

import { onArtworkChange, parishBackgroundSets, setFileUrl } from "/js/backgrounds.js";
import { ask } from "/js/control/made.js";
import { app, call, el, helpLink, toast } from "/js/control/util.js";

/** The places a set has a picture for (bgsets.rs ROLES), with what each is for. */
export const PLACES = [
  ["glass-light", "Sanctuary · prayers", "Light middle panel behind dark text."],
  ["glass-dark", "Sanctuary · title cards", "Darker middle panel behind light text."],
  ["glass-charcoal", "Sanctuary · psalms", "Dark charcoal middle panel behind light text. Without one, the title-card picture is used."],
  ["lyrics", "Sanctuary · hymn words", "Without one, hymns are on black."],
  ["panel-dark", "Live stream · prayers", "Text at the left, the camera at the right."],
  ["panel-light", "Live stream · hymns", "The wide text panel, light in colour."],
  ["bar-bottom", "Live stream · bar across the bottom", "Psalms, the Eucharistic Prayer, the Gospel."],
  ["lower-third", "Live stream · lower third", "Readings, the sermon, announcements."],
  ["lower-third-frame", "Live stream · lower-third box", "The box alone on a transparent background (PNG), drawn over the key colour."],
  ["window", "Live stream · welcome window", "Before and after the service."],
];

const SEASON_NOTE =
  "Tick none to use it for any. The set naming both the colour and the season is used before one naming only one; a set with none ticked is used only by services that choose it in Service settings → Slides and screens.";

/** Opens the window; `select` a set's id to start with. */
export async function openBackgroundSets(select = null) {
  let sets = parishBackgroundSets();
  let current = select ?? sets[0]?.id ?? null;
  const list = el("div.bgset-list");
  const pane = el("div.bgset-pane");
  const reload = async () => {
    sets = (await call("background_sets")) ?? [];
    if (!sets.some((s) => s.id === current)) current = sets[0]?.id ?? null;
    draw();
  };
  const newSet = async () => {
    const r = await ask("New background set", [["Name", "e.g. Christmas, Patronal Festival"]], "Make the set", "Then tick the colours and seasons it is for, and add its pictures.");
    if (!r?.[0]) return;
    const id = await call("background_set_save", { id: null, set: { name: r[0], colors: [], seasons: [] } });
    if (!id) return;
    current = id;
    await reload();
  };
  const drawList = () =>
    list.replaceChildren(
      ...sets.map((s) =>
        el(
          `button.bgset-item${s.id === current ? ".active" : ""}`,
          { onclick: () => ((current = s.id), draw()) },
          el("strong", {}, s.name),
          el("span.muted.small", {}, usedFor(s)),
        ),
      ),
      el("button.small", { disabled: app.readonly, onclick: newSet }, "＋ New set"),
      el(
        "p.muted.small",
        {},
        "Without a set of the parish's own, the built-in artwork is used: Green, White, Advent (blue, and violet in Advent), Lent (violet), Blood Red (red in Holy Week), Black and Bright Red. A parish set for the same colour and season takes its place.",
      ),
    );
  const drawPane = () => {
    const s = sets.find((x) => x.id === current);
    if (!s) {
      pane.replaceChildren(el("p.muted", {}, "No sets yet. Click ＋ New set to make one."));
      return;
    }
    const v = app.vocab ?? {};
    const name = el("input", { value: s.name, disabled: app.readonly });
    const tick = (key, label, on) => el("label.bgset-tick", {}, el("input", { type: "checkbox", value: key, checked: on, disabled: app.readonly }), label);
    const colors = el("div.bgset-ticks", {}, (v.colors ?? []).map((c) => tick(c.key, c.key, s.colors?.includes(c.key))));
    const seasons = el("div.bgset-ticks", {}, (v.seasons ?? []).map((x) => tick(x.key, x.label, s.seasons?.includes(x.key))));
    const dark = el("input", { type: "checkbox", checked: Boolean(s.dark_text), disabled: app.readonly });
    const ticked = (box) => [...box.querySelectorAll("input:checked")].map((i) => i.value);
    const save = async () => {
      const id = await call("background_set_save", { id: s.id, set: { name: name.value, colors: ticked(colors), seasons: ticked(seasons), dark_text: dark.checked } });
      if (!id) return;
      toast("Background set saved");
      await reload();
    };
    for (const input of [name, dark, ...colors.querySelectorAll("input"), ...seasons.querySelectorAll("input")]) input.addEventListener("change", save);
    const add = async (role = null) => {
      const unknown = await call("background_set_add_pictures", { id: s.id, role });
      if (unknown === undefined) return;
      if (unknown.length) toast(`Not added (name each file for its place, e.g. sanctuary-prayers.png): ${unknown.join(", ")}`, "warn");
      await reload();
    };
    const remove = async (role) => {
      if ((await call("background_set_remove_picture", { id: s.id, role })) === undefined) return;
      await reload();
    };
    const del = async () => {
      if (!confirm(`Delete the background set “${s.name}” and its pictures? Services that chose it go back to choosing by colour and season.`)) return;
      if ((await call("background_set_delete", { id: s.id })) === undefined) return;
      toast("Background set deleted");
      await reload();
    };
    const tiles = PLACES.map(([role, label, note]) => {
      const file = s.files?.[role];
      return el(
        `div.bgset-tile${file ? "" : ".empty"}`,
        {},
        el("div.bgset-thumb", file ? { style: { backgroundImage: `url("${setFileUrl(file)}")` } } : {}, file ? "" : "Built-in"),
        el("div.bgset-label", {}, el("strong", {}, label), el("span.muted.small", {}, note)),
        el(
          "div.bgset-tile-actions",
          {},
          el("button.small", { disabled: app.readonly, onclick: () => add(role) }, file ? "Replace…" : "Choose…"),
          file ? el("button.small", { disabled: app.readonly, onclick: () => remove(role) }, "Remove") : null,
        ),
      );
    });
    pane.replaceChildren(
      el("label.field", {}, el("span", {}, "Name"), name),
      el("div.field", {}, el("span", {}, "Colours"), colors),
      el("div.field", {}, el("span", {}, "Seasons"), seasons),
      el("p.muted.small", {}, SEASON_NOTE),
      el("label.field.check", {}, dark, el("span", {}, "The lower-third box is light: its words are drawn dark")),
      el(
        "div.bgset-pictures-head",
        {},
        el("strong", {}, "Pictures"),
        el("span.muted.small", {}, " 1920 × 1080. A place without a picture uses the built-in artwork."),
        el("span.spacer"),
        el("button.small.primary", { disabled: app.readonly, title: "Choose several at once: each goes in the place its file name says (sanctuary-prayers.png, stream-prayers.jpg …)", onclick: () => add(null) }, "Add pictures…"),
      ),
      el("div.bgset-grid", {}, tiles),
      el("div.bgset-delete", {}, el("button.small.danger-btn", { disabled: app.readonly, onclick: del }, "Delete this set")),
    );
  };
  const draw = () => {
    drawList();
    drawPane();
  };
  const close = () => {
    overlay.remove();
    document.removeEventListener("keydown", keys, true);
    stop();
  };
  const keys = (e) => {
    if (e.key === "Escape" && overlay === [...document.querySelectorAll(".modal-overlay")].at(-1)) {
      e.stopPropagation();
      close();
    }
  };
  document.addEventListener("keydown", keys, true);
  const overlay = el(
    "div.modal-overlay",
    { onmousedown: (e) => e.target === overlay && close() },
    el(
      "div.modal.wide.bgset-modal",
      {},
      el("h3", {}, "Background sets", helpLink("Slide-Layouts-and-Backgrounds#background-sets")),
      el("p.muted.small", {}, "The parish's own pictures behind the slides, a set for a season or colour (Christmas, a patronal festival …). Shared with every computer through the parish library."),
      el("div.bgset-body", {}, list, pane),
      el("div.modal-actions", {}, el("span.spacer"), el("button.primary", { onclick: close }, "Done")),
    ),
  );
  document.body.append(overlay);
  // Changed on another computer while open.
  const stop = onArtworkChange(() => overlay.isConnected && reload());
  await reload();
}

/** "White · Christmas", or how it is used when it names neither. */
function usedFor(s) {
  const seasons = (app.vocab?.seasons ?? []).filter((x) => s.seasons?.includes(x.key)).map((x) => x.label);
  const parts = [...(s.colors ?? []), ...seasons];
  return parts.length ? parts.join(" · ") : "Chosen in Service settings";
}
