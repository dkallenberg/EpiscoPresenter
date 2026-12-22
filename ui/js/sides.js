/**
 * A psalm said side to side: the right side of the church (facing the
 * front) takes one verse, the left side the next, each side's verses in its
 * own colour. The same as crates/episco-core/src/sides.rs, which prints it.
 *
 * Front matter: `sides` (the side that takes the first verse, "right" or
 * "left"), `right_color` and `left_color` (by name from SIDE_COLORS). A
 * verse in plain type is the first side's, one in bold the other side's;
 * with sides the bold is not shown, the colour says whose it is.
 */

/** The colours a side can be given: name → colour. */
export const SIDE_COLORS = [
  ["red", "#c00000"],
  ["green", "#2e7d32"],
  ["blue", "#1f5fbf"],
  ["purple", "#7b3fa0"],
  ["orange", "#d26a00"],
  ["brown", "#8b5a2b"],
  ["teal", "#00808a"],
  ["black", "#000000"],
];

/** Lighter shades for light-text slides, by screen: the printed ones are too
 *  dark on the sanctuary's charcoal, and look blurred. Those not here are
 *  as printed; on the stream's coloured bar only the red is lighter. */
const RED = "#ff4d42";
const ON_DARK = {
  sanctuary: { red: RED, blue: "#6ea8ff", purple: "#c78bea", brown: "#c9965f", black: "#e0e0e0" },
  stream: { red: RED },
};

const extra = (doc, key) => doc?.meta?.extra?.find(([k]) => k === key)?.[1];
const colorName = (name, fallback) => SIDE_COLORS.find(([n]) => n === (name ?? "").trim().toLowerCase())?.[0] ?? fallback;
export const sideHex = (name) => SIDE_COLORS.find(([n]) => n === name)?.[1] ?? "#000000";

/** The psalm's sides (`{ first, right, left }`, colours by name), or null. */
export function psalmSides(doc) {
  const first = (extra(doc, "sides") ?? "").trim().toLowerCase();
  if (first !== "right" && first !== "left") return null;
  return { first, right: colorName(extra(doc, "right_color"), "red"), left: colorName(extra(doc, "left_color"), "green") };
}

const words = (b) => (b.lines ?? []).flat().filter((x) => !["", "*"].includes(x.text.trim()));

/** The side ("right" or "left") that takes a verse: bold, the second side. */
export function verseSide(sides, b) {
  const w = words(b);
  const second = w.length > 0 && w.every((x) => x.bold);
  return second ? (sides.first === "right" ? "left" : "right") : sides.first;
}

/** A verse's colour (#rrggbb); `dark`, its shade for that screen's light-text slides. */
export function verseColor(sides, b, dark = null) {
  const name = sides[verseSide(sides, b)];
  return ON_DARK[dark]?.[name] ?? sideHex(name);
}
