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

/** Lighter shades for light-text slides on the sanctuary screen (charcoal):
 *  the printed ones are too dark there, and look blurred. Those not here
 *  read well on both. */
const ON_DARK = { red: "#ff4d42", blue: "#6ea8ff", purple: "#c78bea", brown: "#c9965f", black: "#e0e0e0" };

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

/** A verse's colour (#rrggbb); `onDark`, its shade for a dark slide. */
export function verseColor(sides, b, onDark = false) {
  const name = sides[verseSide(sides, b)];
  return (onDark && ON_DARK[name]) || sideHex(name);
}
