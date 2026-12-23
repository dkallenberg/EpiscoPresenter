// Links each module given (absolute paths) with everything it imports, and
// runs none of them. Fails, naming the module, when one doesn't parse or
// imports a name that isn't exported. Run by modules.test.mjs.
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { UI } from "./setup.mjs";

const made = new Map();
function module(file) {
  if (!made.has(file)) made.set(file, new vm.SourceTextModule(fs.readFileSync(file, "utf8"), { identifier: file }));
  return made.get(file);
}
const find = (spec, from) => module(spec.startsWith("/") ? path.join(UI, spec) : path.resolve(path.dirname(from.identifier), spec));

let bad = 0;
for (const file of process.argv.slice(2)) {
  try {
    const m = module(file);
    if (m.status === "unlinked") await m.link(find);
  } catch (e) {
    bad = 1;
    console.error(`${path.relative(UI, file)}: ${e.message}`);
  }
}
process.exit(bad);
