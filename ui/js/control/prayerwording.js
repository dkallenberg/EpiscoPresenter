// The Wording screen: how the prayer list's names are read into each
// form's petitions (prayer-wording.json; src-tauri/src/prayer_list.rs,
// episco-core names.rs). For each place for names: the words read with the
// names (N. for them) and whose names are read there. The words read with
// no names stay the Prayer Book's.

import { app, call, el, toast } from "/js/control/util.js";
import { popup } from "/js/control/todo.js";

/** The Wording screen, for `form` (a library id) or the open service's. */
export function openWording(form = null) {
  return openWordingNow(form).catch((e) => {
    console.error(e);
    toast(`The wording could not open: ${e?.message ?? e}`, "error");
  });
}

/** "Name, N.." ↔ the line shown (N.) and "ends the sentence". */
const shown = (withText) => ({ text: withText.replace("N..", "N."), stop: withText.includes("N..") });
const stored = (text, stop) => (stop ? text.replace("N.", "N..") : text);

/** Why the wording can't be saved, if it can't (as names.rs checks it). */
function problem(groups, text) {
  if (!groups.length) return "Tick whose names are read here.";
  const n = text.split("N.").length - 1;
  if (n === 0) return "Put N. where the names go.";
  if (n > 1) return "N. is there more than once: the names are read in one place.";
  if (/\{\{|\}\}|\|/.test(text)) return "The wording can't have {{, }} or | in it.";
  return null;
}

async function openWordingNow(form) {
  let v = await call("prayer_wording_get", { form, draft: null });
  if (!v) return;
  const label = (g) => v.groups.find((x) => x.key === g)?.label ?? g;
  // Each place being edited, by position: { groups: [...], text, stop }.
  let rows = [];
  let stale = [];
  let dirty = false;
  const body = el("div.wording-rows");
  const picker = el("select", {
    onchange: async () => {
      if (dirty && !confirm("Leave this form without saving its wording?")) {
        picker.value = v.form;
        return;
      }
      const next = await call("prayer_wording_get", { form: picker.value, draft: null });
      if (next) {
        v = next;
        start();
      }
    },
  });
  const note = el("p.small.muted");

  const draft = () => [
    ...rows
      .filter((r) => r.groups.join("+") !== r.row.planner.groups.join("+") || stored(r.text, r.stop) !== r.row.planner.with)
      .map((r) => ({ at: r.row.at, planner: r.row.planner, groups: r.groups, with: stored(r.text, r.stop) })),
    ...stale,
  ];

  // The previews, read again as the wording changes (not saved).
  let timer = null;
  const refresh = () => {
    dirty = true;
    clearTimeout(timer);
    timer = setTimeout(async () => {
      const ok = rows.filter((r) => !problem(r.groups, r.text));
      const places = draft().filter((d) => d.at === undefined || ok.some((r) => r.row.at === d.at) || stale.includes(d));
      const p = await call("prayer_wording_get", { form: v.form, draft: places });
      if (!p) return;
      for (const r of rows) {
        const now = p.rows.find((x) => x.at === r.row.at);
        if (now) r.preview(now);
      }
    }, 250);
  };

  const rowNode = (row) => {
    const r = { row, groups: [...row.groups], ...shown(row.with) };
    const input = el("input.wording-with", {
      value: r.text,
      placeholder: ", especially N.",
      oninput: () => ((r.text = input.value), changed()),
    });
    const stop = el("input", { type: "checkbox", checked: r.stop, onchange: () => ((r.stop = stop.checked), changed()) });
    const ticks = v.groups.map((g) => {
      const box = el("input", {
        type: "checkbox",
        checked: r.groups.includes(g.key),
        onchange: () => {
          r.groups = v.groups.map((x) => x.key).filter((k) => (k === g.key ? box.checked : r.groups.includes(k)));
          changed();
        },
      });
      return el("label.wording-group", {}, box, g.label);
    });
    const whose = el("summary.small");
    const showWhose = () => (whose.textContent = `Whose names: ${r.groups.map(label).join(", ") || "none"}`);
    showWhose();
    const warn = el("p.small.warn-text", { hidden: true });
    const mark = el("span.wording-mark.small", {}, "Changed");
    const withNames = el("p.small");
    const without = el("p.small.muted");
    const reset = el("button.small.link", {
      title: "The words and names as the Planner has them",
      onclick: () => {
        r.groups = [...row.planner.groups];
        Object.assign(r, shown(row.planner.with));
        input.value = r.text;
        stop.checked = r.stop;
        ticks.forEach((t, i) => (t.firstChild.checked = r.groups.includes(v.groups[i].key)));
        changed();
      },
    }, "As the Planner has it");
    const changed = () => {
      showWhose();
      const p = problem(r.groups, r.text);
      warn.textContent = p ?? "";
      warn.hidden = !p;
      const planner = r.groups.join("+") === row.planner.groups.join("+") && stored(r.text, r.stop) === row.planner.with;
      mark.hidden = planner;
      reset.hidden = planner;
      refresh();
    };
    r.preview = (now) => {
      withNames.textContent = `With names: “${now.with_names}”`;
      without.textContent = `With none: “${now.without_names}” (as the Prayer Book)`;
    };
    r.preview(row);
    mark.hidden = !row.reworded;
    reset.hidden = !row.reworded;
    rows.push(r);
    return el(
      "section.wording-row",
      {},
      el(
        "p.wording-petition",
        {},
        el("span.muted", {}, row.before),
        el("span.wording-place", { title: row.planner.groups.map(label).join(", ") }, " names "),
        el("span.muted", {}, row.after),
        mark,
      ),
      el(
        "div.wording-edit",
        {},
        el("label.field", {}, el("span", {}, "Read with the names (N. for them)"), input),
        el("label.field.check.small", {}, stop, el("span", {}, "Full stop after the names")),
      ),
      el("details.wording-whose", {}, whose, el("div.wording-groups", {}, ticks)),
      warn,
      withNames,
      without,
      reset,
    );
  };

  const start = () => {
    rows = [];
    stale = [...v.stale];
    dirty = false;
    picker.replaceChildren(...v.forms.map(([id, l]) => el("option", { value: id, selected: id === v.form }, l)));
    const staleNodes = stale.map((s) => {
      const node = el(
        "div.wording-stale.small",
        {},
        el(
          "span",
          {},
          `Your wording “${s.with}” (${s.groups.map(label).join(", ")}) was for a petition whose text has changed in this version of the Planner, so it isn't used. Word the petition again below, then remove this.`,
        ),
        el("button.small", { onclick: () => ((stale = stale.filter((x) => x !== s)), node.remove(), refresh()) }, "Remove"),
      );
      return node;
    });
    body.replaceChildren(
      ...staleNodes,
      ...(v.rows.length ? v.rows.map(rowNode) : [el("p.muted", {}, "This form has no places for names.")]),
    );
    note.textContent = v.open_edited_by_hand
      ? "The open service's prayers were changed by hand, so they keep that text. Use Names… (Service settings) to read the names in again."
      : "";
  };

  const save = async () => {
    const bad = rows.find((r) => problem(r.groups, r.text));
    if (bad) {
      toast(problem(bad.groups, bad.text), "warn");
      return false;
    }
    const back = await call("prayer_wording_set", { form: v.form, places: draft() });
    if (!back) return false;
    toast("Wording saved");
    app.emit("service");
    return true;
  };

  start();
  popup({
    title: "Wording of the names",
    about:
      "How the prayer list's names are read into each petition. A petition with no names always reads as the Prayer Book. Saving changes every service that uses this form: the open service now, others when opened. The examples use the prayer list's names, or sample names for a group with none.",
    body: [el("label.field", {}, el("span", {}, "Form"), picker), body, note],
    save,
    wide: true,
  });
}
