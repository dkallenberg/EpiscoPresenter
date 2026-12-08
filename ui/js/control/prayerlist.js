// The parish prayer list and the names read in each service's Prayers of
// the People (src-tauri/src/prayer_list.rs, episco-core names.rs).
//
// * openPrayerList(): the list, by group, each name with how long it has
//   been on; Keep again, remove, add, Import Weaver list….
// * checkPrayerList(): the open service's names by place (To do's "Check
//   the prayer list", and Names… in Service settings). A box left blank
//   keeps the Prayer Book's words.
// * prayerSettingsPane(): Parish details → Prayer list.
// * The wording around the names: prayerwording.js (Wording… here).

import { invoke } from "/js/bridge.js";
import { app, call, el, toast } from "/js/control/util.js";
import { popup } from "/js/control/todo.js";
import { openWording } from "/js/control/prayerwording.js";

const field = (label, control) => el("label.field", {}, el("span", {}, label), control);

/** "sunday 10:30" → "Sunday 10:30". */
const keyLabel = (k) => k.charAt(0).toUpperCase() + k.slice(1);

/** Names typed one to a line (or with commas) → a list. */
const linesOf = (text) =>
  text
    .split(/\n/)
    .flatMap((l) => (l.includes(";") ? l.split(";") : [l]))
    .map((n) => n.trim())
    .filter(Boolean);

/** A screen that fails says so, instead of not opening. */
function report(promise) {
  return promise.catch((e) => {
    console.error(e);
    toast(`The prayer list could not open: ${e?.message ?? e}`, "error");
  });
}

// ---------- the prayer list ----------

/** The prayer list: every group's names, with their weeks on the list. */
export function openPrayerList(...args) {
  return report(openPrayerListNow(...args));
}

async function openPrayerListNow(focusGroup = null) {
  let view = await call("prayer_list_get");
  if (!view) return;
  const perService = view.settings.list_per_service && view.services.length > 0;
  let list = "";
  // Each list's names as rows, with how each stands (kept when saving).
  const lists = {};
  const load = () => {
    lists[""] = view.list.names.map((n, i) => ({ ...n, _s: view.weeks[""]?.[i] }));
    for (const [k] of view.services) lists[k] = (view.list.by_service?.[k] ?? []).map((n, i) => ({ ...n, _s: view.weeks[k]?.[i] }));
  };
  load();
  const tabs = el("div.seg.parish-tabs");
  const body = el("div.prayer-groups");
  // "Changes rarely" starts folded, unless asked to show one of its groups.
  let rarelyOpen = !!focusGroup && !view.groups.find((g) => g.key === focusGroup)?.weekly;
  const rarelySummary = () => {
    const standing = new Set(view.groups.filter((g) => !g.weekly).map((g) => g.key));
    const names = lists[list].filter((n) => standing.has(n.group) && n.name.trim()).map((n) => n.name.trim());
    if (!names.length) return "bishops, clergy, town, saints: none yet";
    return names.length > 6 ? `${names.slice(0, 6).join(", ")} and ${names.length - 6} more` : names.join(", ");
  };
  const render = () => {
    tabs.hidden = !perService;
    tabs.replaceChildren(
      ...[["", "Other services"], ...view.services].map(([k, l]) =>
        el(`button${k === list ? ".active" : ""}`, { onclick: () => ((list = k), render()) }, k ? l : "Any other service"),
      ),
    );
    const rows = lists[list];
    const section = (g) => {
      const mine = rows.filter((n) => n.group === g.key);
      const add = () => {
        rows.push({ group: g.key, name: "", title: "", added: "", added_by: "" });
        render();
        body.querySelector(`[data-group="${g.key}"] .prayer-row:last-of-type input`)?.focus();
      };
      const name = (n) =>
        el("input", {
          value: n.name,
          placeholder: g.weekly ? "A name, as it is to be read" : g.titled ? "Name, e.g. Fr. Thomas" : g.key === "saints" ? "e.g. Thomas" : "e.g. Riverton",
          oninput: (e) => (n.name = e.target.value),
          onkeydown: (e) => e.key === "Enter" && (e.preventDefault(), add()),
        });
      const remove = (n) =>
        el("button.small.staff-remove", { title: "Take off the list", onclick: () => (rows.splice(rows.indexOf(n), 1), render()) }, "✕");
      return el(
        `section.prayer-group${g.weekly ? "" : ".standing"}`,
        { dataset: { group: g.key } },
        el("h4", {}, g.label, el("span.muted.small", {}, mine.length ? ` · ${mine.length}` : "")),
        ...mine.map((n) =>
          !g.titled && !g.weekly
            ? el(
                "div.prayer-row.titled",
                {},
                name(n),
                el("span.small.muted", {}, g.key === "community" ? "“For Riverton, for every city …”" : g.key === "saints" ? "“In the communion of Thomas and of all the saints …”" : ""),
                remove(n),
              )
            : g.weekly
            ? el(
                "div.prayer-row",
                {},
                name(n),
                el(
                  `span.small.prayer-weeks${n._s?.due ? ".warn-text" : ".muted"}`,
                  { title: n.added ? `Added ${n.added}${n.added_by ? ` by ${n.added_by}` : ""}` : "Added when saved" },
                  n.added ? (n._s?.weeks ?? "") + (n._s?.due ? " · last week" : "") : "new",
                ),
                el(
                  "button.small",
                  { title: "Start this name's weeks on the list again from today", disabled: !n.added, onclick: () => ((n.added = ""), (n._s = null), render()) },
                  "Keep again",
                ),
                remove(n),
              )
            : el(
                "div.prayer-row.titled",
                {},
                name(n),
                el("input", {
                  value: n.title ?? "",
                  placeholder: g.title ? `${g.title} (the usual)` : "Title, e.g. Rector",
                  title: "Read after the name: “Fr. Thomas, Rector”",
                  oninput: (e) => (n.title = e.target.value),
                }),
                remove(n),
              ),
        ),
        el("button.small.link", { onclick: add }, "+ Add a name"),
      );
    };
    body.replaceChildren(
      el(
        "details.prayer-rarely",
        { open: rarelyOpen, ontoggle: (e) => (rarelyOpen = e.target.open) },
        el(
          "summary.prayer-part",
          {},
          "Changes rarely",
          el("span.muted.small", {}, ` — ${rarelySummary()}`),
        ),
        el("div.prayer-part-groups", {}, view.groups.filter((g) => !g.weekly).map(section)),
      ),
      el("h3.prayer-part", {}, "Week to week"),
      el("div.prayer-part-groups", {}, view.groups.filter((g) => g.weekly).map(section)),
    );
  };
  const file = el("input", {
    type: "file",
    accept: ".json,application/json",
    hidden: true,
    onchange: async (e) => {
      const f = e.target.files?.[0];
      e.target.value = "";
      if (!f) return;
      const added = await call("prayer_list_import_weaver", { json: await f.text(), service: list || null });
      if (added === undefined) return;
      toast(added ? `${added} name${added === 1 ? "" : "s"} added from the Weaver list` : "Every name in it is already on the list");
      view = (await call("prayer_list_get")) ?? view;
      load();
      render();
    },
  });
  const settings = view.settings;
  const rule = settings.drop_after_weeks
    ? `Names are dropped after ${settings.drop_after_weeks} week${settings.drop_after_weeks === 1 ? "" : "s"} on the list (Parish details → Prayer list).`
    : "Names stay on the list until they are taken off (Parish details → Prayer list).";
  const save = async () => {
    const clean = (rows) => rows.filter((n) => n.name.trim()).map(({ _s, ...n }) => n);
    const out = { names: clean(lists[""]), by_service: {} };
    for (const [k] of view.services) if (lists[k]?.length) out.by_service[k] = clean(lists[k]);
    const back = await call("prayer_list_set", { list: out });
    if (!back) return false;
    toast("Prayer list saved");
    app.emit("service");
    return true;
  };
  const { overlay } = popup({
    title: "Prayer list",
    about: `The names read in the Prayers of the People. A service follows this list until the list is checked for it (To do); then it keeps its own names. ${rule}`,
    body: [
      tabs,
      body,
      file,
      el(
        "div.prayer-list-actions",
        {},
        el("button.small", { onclick: () => file.click(), title: "Add the names from a Prayers of the People Weaver export (.json)" }, "Import Weaver list…"),
        el("button.small", { onclick: () => openWording(), title: "The words read with the names in each petition" }, "Wording…"),
      ),
    ],
    save,
    wide: true,
  });
  render();
  if (focusGroup) overlay.querySelector(`[data-group="${focusGroup}"]`)?.scrollIntoView({ block: "center" });
}

// ---------- the open service's names ----------

/** The open service's names, by place; Save marks the list checked. */
export function checkPrayerList(...args) {
  return report(checkPrayerListNow(...args));
}

async function checkPrayerListNow() {
  const v = await call("service_prayer_names");
  if (!v) return;
  if (!v.has_places) {
    return toast("This service's Prayers of the People have no places for names (a parish version made before they had them, or none at all).", "warn");
  }
  const boxes = {};
  const listed = (g) => v.list.filter((n) => n.group === g);
  const weekly = v.groups.filter((g) => g.weekly);
  const standing = v.groups.filter((g) => !g.weekly);
  const groups = weekly.map((grp) => {
    const g = grp.key;
    boxes[g] = el("textarea", { rows: Math.max(2, (v.names.names[g] ?? []).length + 1), placeholder: "Blank: the Prayer Book's words" }, (v.names.names[g] ?? []).join("\n"));
    const petitions = v.places.filter((p) => p.groups.includes(g)).map((p) => p.petition || p.with);
    const onList = listed(g);
    return el(
      "div.prayer-check",
      {},
      field(grp.label, boxes[g]),
      el(
        "div.prayer-check-side",
        {},
        petitions.map((p) => el("p.small.muted.prayer-petition", {}, `“${p}”`)),
        onList.length
          ? el(
              "ul.prayer-weeks-list",
              {},
              onList.map((n) =>
                el(
                  `li.small${n.dropped ? ".muted" : n.due ? ".warn-text" : ""}`,
                  { title: n.added ? `Added ${n.added}${n.added_by ? ` by ${n.added_by}` : ""}` : "" },
                  `${n.name} — ${n.weeks}${n.dropped ? " (dropped by then)" : n.due ? " (last week)" : ""}`,
                ),
              ),
            )
          : el("p.small.muted", {}, "None on the prayer list."),
      ),
    );
  });
  // The bishops, clergy and the rest: as the prayer list has them.
  const standingNames = standing.flatMap((g) => v.list_names[g.key] ?? []);
  const standingNote = standing.length
    ? el(
        "p.small.muted",
        {},
        standingNames.length ? `Also read, from the prayer list: ${standingNames.join("; ")}.` : "No bishops, clergy or others on the prayer list: those petitions keep the Prayer Book's words.",
      )
    : null;
  const fromList = () => {
    for (const g of weekly) boxes[g.key].value = (v.list_names[g.key] ?? []).join("\n");
  };
  const names = () => Object.fromEntries(weekly.map((g) => [g.key, linesOf(boxes[g.key].value)]));
  const save = async () => {
    const args = { names: names(), checked: true };
    try {
      await invoke("service_set_prayer_names", args);
    } catch (e) {
      if (!String(e).includes("edited by hand")) return toast(String(e), "error"), false;
      const ok = confirm(
        "These prayers were changed by hand since the names were put in. Putting the names in again replaces those changes with the parish version's text. Go ahead?",
      );
      if (!ok) return false;
      if ((await call("service_set_prayer_names", { ...args, overHandEdits: true })) === undefined) return false;
    }
    toast("Prayer list checked ✓");
    app.emit("service");
    return true;
  };
  const date = new Date(`${v.date}T12:00:00`).toLocaleDateString(undefined, { month: "long", day: "numeric" });
  popup({
    title: "Check the prayer list",
    about: `This week's names in ${v.form || "the Prayers of the People"} on ${date}, one to a line. A box left blank keeps the Prayer Book's words. Beside each, the prayer list and how long each name has been on.`,
    body: [
      v.names.checked ? el("p.small.ok-text", {}, `Checked${v.names.checked_by ? ` by ${v.names.checked_by}` : ""}${v.names.checked_on ? ` on ${v.names.checked_on}` : ""}.`) : null,
      el("div.prayer-checks", {}, groups),
      standingNote,
      el(
        "div.prayer-list-actions",
        {},
        el("button.small", { onclick: fromList, title: "Put in the names on the prayer list now" }, "Use the prayer list"),
        el("button.small", { onclick: () => openWording(), title: "The words read with the names in each petition (saved for every service with this form)" }, "Wording…"),
      ),
    ],
    save,
    saveLabel: "Checked ✓",
    more: ["Edit the prayer list…", () => openPrayerList()],
    wide: true,
  });
}

/** The To do line, if the open service needs one. */
export async function prayerTodo() {
  if (app.mode !== "planner" || !app.service) return null;
  let v;
  try {
    v = await invoke("service_prayer_names");
  } catch {
    return null;
  }
  if (!v?.has_places || v.names.checked) return null;
  const due = v.list.filter((n) => n.due || n.dropped).length;
  return [`Check the prayer list${due ? ` (${due} name${due === 1 ? "" : "s"} near the end of their weeks)` : ""}`, () => checkPrayerList()];
}

// ---------- Parish details → Prayer list ----------

/** The prayer-list settings for Parish details: { node, value() }. */
export async function prayerSettingsPane(settings) {
  const view = (await call("prayer_list_get")) ?? { groups: [], services: [] };
  const s = {
    drop_after_weeks: null,
    drop_after_by_group: {},
    list_per_service: false,
    sick_off_website: false,
    titles: "name_comma_title",
    joining: "commas",
    ...(settings ?? {}),
  };
  // A number of weeks, shown only with "Dropped after".
  const weeks = (value) => {
    const input = el("input.prayer-n", { type: "number", min: 1, max: 104, value: value ?? 4 });
    const box = el("span.prayer-weeks-box", {}, input, el("span.muted.small", {}, "weeks"));
    box.input = input;
    return box;
  };
  const keepSel = (value, withParish) =>
    el(
      "select",
      {},
      [...(withParish ? [["parish", "As the parish"]] : []), ["never", "Until taken off the list"], ["weeks", "Dropped after"]].map(([k, l]) =>
        el("option", { value: k, selected: k === value }, l),
      ),
    );
  const parishKeep = keepSel(s.drop_after_weeks ? "weeks" : "never", false);
  const parishWeeks = weeks(s.drop_after_weeks);
  const showN = (sel, n) => (n.hidden = sel.value !== "weeks");
  parishKeep.addEventListener("change", () => showN(parishKeep, parishWeeks));
  showN(parishKeep, parishWeeks);
  const groups = view.groups.filter((x) => x.weekly).map(({ key: g, label }) => {
    const has = Object.hasOwn(s.drop_after_by_group, g);
    const own = s.drop_after_by_group[g];
    const sel = keepSel(!has ? "parish" : own ? "weeks" : "never", true);
    const n = weeks(own);
    sel.addEventListener("change", () => showN(sel, n));
    showN(sel, n);
    return { g, sel, n, node: el("div.prayer-rule", {}, el("span", {}, label), sel, n) };
  });
  const per = el("select", {}, [
    el("option", { value: "one", selected: !s.list_per_service }, "One prayer list for every service"),
    el("option", { value: "each", selected: s.list_per_service }, "A list for each regular service"),
  ]);
  const sick = el("input", { type: "checkbox", checked: s.sick_off_website });
  const choose = (value, options) => el("select", {}, options.map(([k, l]) => el("option", { value: k, selected: k === value }, l)));
  const titles = choose(s.titles, [
    ["name_comma_title", "Douglas, our Bishop"],
    ["name_title", "Douglas our Bishop"],
    ["title_name", "our Bishop Douglas"],
  ]);
  const joining = choose(s.joining, [
    ["commas", "Mary, Robert, and David"],
    ["no_serial_comma", "Mary, Robert and David"],
    ["semicolons", "Mary; Robert; David"],
  ]);
  const node = el(
    "div.parish-pane.parish-prayers",
    { hidden: true },
    el("p.muted.small", {}, "The prayer list's names are read in each service's Prayers of the People. Edit the names with Prayer list… (in the Bulletin tab)."),
    field("Lists", per),
    el("p.muted.small", {}, view.services.length ? "With a list for each, a service uses its regular service's list (by its day and time), else the list for any other service." : "A list for each needs the regular services (Services tab)."),
    el("div.field", {}, el("span", {}, "The sick, the departed and thanksgivings stay on the list"), el("div.prayer-rule", {}, parishKeep, parishWeeks)),
    el("details", {}, el("summary.small", {}, "A rule for each group"), el("div.prayer-rules", {}, groups.map((x) => x.node))),
    el("label.field.check", {}, sick, el("span", {}, "Leave the names of the sick off the website bulletin (the printed bulletin and the script keep them)")),
    el("h4.prayer-part", {}, "How names are read"),
    field("Bishops' titles", titles),
    el("p.muted.small", {}, "Clergy and others are always read name, then title: “Fr. Thomas, Rector”."),
    field("Several names", joining),
    el("p.muted.small", {}, "Names with a comma in them (“Fr. Thomas, Rector”) are kept apart with semicolons. The words around the names in each petition: Wording… in Prayer list."),
  );
  const num = (box) => Math.max(1, Math.min(104, parseInt(box.input.value, 10) || 4));
  return {
    node,
    value: () => ({
      drop_after_weeks: parishKeep.value === "weeks" ? num(parishWeeks) : null,
      drop_after_by_group: Object.fromEntries(
        groups.filter((x) => x.sel.value !== "parish").map((x) => [x.g, x.sel.value === "weeks" ? num(x.n) : null]),
      ),
      list_per_service: per.value === "each",
      sick_off_website: sick.checked,
      titles: titles.value,
      joining: joining.value,
    }),
  };
}
