// Lets the tests import the app's pages' modules as the pages do
// ("/js/control/util.js"), from ui/, without a browser. Only what the
// modules touch as they load is stood in for; nothing is drawn.
//
//     node --test tests/ui/*.test.mjs
import { registerHooks } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";
import path from "node:path";

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
export const UI = path.join(ROOT, "ui");

registerHooks({
  resolve(specifier, context, next) {
    return next(specifier.startsWith("/js/") ? pathToFileURL(path.join(UI, specifier)).href : specifier, context);
  },
  load(url, context, next) {
    // They are modules, with no package.json to say so.
    return next(url, url.startsWith(pathToFileURL(UI).href) ? { ...context, format: "module" } : context);
  },
});

globalThis.window ??= { addEventListener() {} };
