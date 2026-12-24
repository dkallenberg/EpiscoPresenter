// Fitting the bulletin's cover once it is drawn, in the preview and on the
// printed pages.

/** A picture beside the cover's title is as tall as the title, day and
 *  date (bulletin.rs guesses; here it is measured, again as the picture's
 *  width narrows the title's column). */
export function fitCoverPicture(page) {
  const c = page.querySelector(".cover.beside");
  const pic = c?.querySelector(".cover-pic");
  const titles = c?.querySelector(".titles");
  if (!pic || !titles) return;
  const fit = () => {
    for (let i = 0; i < 3; i++) {
      const h = `${titles.offsetHeight}px`;
      if (pic.style.height === h) break;
      pic.style.height = h;
    }
  };
  fit();
  pic.querySelector("img")?.addEventListener("load", fit, { once: true });
}

/** A title page's caption: smaller as needed (from 1.4 times the text's
 *  size down to its size) to keep it to two lines, or to the lines as
 *  typed. Again once the picture, which sets its width, has loaded. */
export function fitCoverCaption(page) {
  const cap = page.querySelector(".cover-caption");
  if (!cap) return;
  const most = Math.max(2, cap.querySelectorAll("br").length + 1);
  const fit = () => {
    for (let em = 1.4; em >= 1; em = Math.round((em - 0.05) * 100) / 100) {
      cap.style.fontSize = `${em}em`;
      const line = parseFloat(getComputedStyle(cap).lineHeight);
      if (cap.offsetHeight <= line * most + 1) break;
    }
    // The picture beside it has the rest of the page's height.
    fitCoverPicture(page);
  };
  fit();
  page.querySelector(".cover.title-page img")?.addEventListener("load", fit, { once: true });
}
