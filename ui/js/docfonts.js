// The fonts a bulletin or script is set in (fonts.rs puts their names in its
// `data-fonts`), loaded before it is measured.

/** Loads the four styles of each font of `doc` (an article.doc), and of
 *  `usual`, the font of text with none chosen, if it is the app's own. */
export async function loadFonts(doc, usual = null) {
  const names = [usual, ...(doc?.dataset.fonts ?? "").split("|")].filter(Boolean);
  const styles = ["", "bold ", "italic ", "italic bold "];
  await Promise.all(names.flatMap((n) => styles.map((s) => document.fonts.load(`${s}12pt "${n}"`, "aé—ā").catch(() => null))));
}
