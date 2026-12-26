// What to say about the files missing from a service before it is marked
// Ready (service_check in src-tauri/src/handoff.rs).

/** The most files named; the rest are counted. */
const MOST = 8;

export const fileName = (path) => path.split(/[\\/]/).pop().replace(/^library:/, "");

/** "• glass.png (Entrance Hymn, The Sermon)" */
function line(f) {
  const items = f.used_by.length > 3 ? [...f.used_by.slice(0, 3), `${f.used_by.length - 3} more`] : f.used_by;
  const where = items.length ? items.join(", ") : "the bulletin's cover or back page";
  return `• ${fileName(f.path)} (${where}${f.bulletin_only && items.length ? "; printed only" : ""})`;
}

export function list(heading, files) {
  if (!files.length) return null;
  const more = files.length > MOST ? [`• and ${files.length - MOST} more`] : [];
  return [heading, ...files.slice(0, MOST).map(line), ...more].join("\n");
}

/** The question to ask, or null when nothing is missing. */
export function missingWords(title, check) {
  if (check?.unreadable) {
    return `“${title}” can't be opened, so it won't open on the presentation computer either:\n\n${check.unreadable}`;
  }
  const files = check?.files ?? [];
  if (!files.length) return null;
  const parts = [
    list("Not found:", files.filter((f) => f.problem === "missing")),
    list("Only on this computer, not in the parish library:", files.filter((f) => f.problem === "only_here")),
  ];
  return [`“${title}” uses files that are missing or are only on this computer.`, ...parts.filter(Boolean), "Open the service and add them again from the Library, or mark it Ready without them."].join("\n\n");
}
