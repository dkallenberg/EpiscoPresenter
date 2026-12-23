// The pages have no build step, so nothing else notices a misspelt import or
// a call to a command the app doesn't have until someone clicks the button.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { ROOT, UI } from "./setup.mjs";

const files = fs
  .readdirSync(path.join(UI, "js"), { recursive: true })
  .filter((f) => f.endsWith(".js"))
  .map((f) => path.join(UI, "js", f));
const read = (f) => fs.readFileSync(f, "utf8");

test("every module parses, and what it imports exists", () => {
  assert.ok(files.length > 30, `found only ${files.length} modules`);
  // Linking checks the names without running anything (link-modules.mjs).
  const r = spawnSync(process.execPath, ["--experimental-vm-modules", "--no-warnings", path.join(ROOT, "tests/ui/link-modules.mjs"), ...files], { encoding: "utf8" });
  assert.equal(r.status, 0, r.stderr || r.stdout);
});

test("every command the pages call is one the app has", () => {
  const lib = read(path.join(ROOT, "src-tauri/src/lib.rs"));
  const list = /generate_handler!\[([\s\S]*?)\]/.exec(lib)[1];
  const has = new Set([...list.matchAll(/(\w+)\s*(?:,|$)/g)].map((m) => m[1]));
  assert.ok(has.size > 100, `found only ${has.size} commands`);
  const called = new Map();
  for (const f of files) for (const m of read(f).matchAll(/\b(?:call|invoke)\(\s*["'](\w+)["']/g)) called.set(m[1], path.relative(ROOT, f));
  assert.ok(called.size > 100, `found only ${called.size} calls`);
  assert.deepEqual([...called].filter(([c]) => !has.has(c)), []);
});

test("every element the control window looks up by id is in its page", () => {
  const html = read(path.join(UI, "index.html"));
  const main = read(path.join(UI, "js/control/main.js"));
  const ids = new Set([...html.matchAll(/\bid="([\w-]+)"/g)].map((m) => m[1]));
  const wanted = [...main.matchAll(/\$\("([\w-]+)"\)/g)].map((m) => m[1]);
  assert.ok(wanted.length > 15);
  assert.deepEqual(wanted.filter((id) => !ids.has(id)), []);
});
