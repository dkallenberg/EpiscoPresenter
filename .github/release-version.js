// The version each app is built as, from the release being made
// (Build installers): v0.3.2-beta.1 → "0.3.2-beta.1", so an installed beta
// knows which beta it is and takes the next (0.3.2-beta.2) and then the
// full release (0.3.2) as updates. Without the label every beta of 0.3.2
// would say 0.3.2, and nothing would be newer to it until 0.3.3.
//
//     node .github/release-version.js <tag>
//
// With a tag, checks that its number is the one in tauri.conf.json and
// writes release-version.json, a config for `tauri build --config`. A
// Windows .msi can't carry a label, so it keeps the plain number, as does
// the Mac's build number (CFBundleVersion). With no tag (installers only),
// writes nothing.
const fs = require("fs");

const tag = (process.argv[2] || "").replace(/^v/, "");
if (!tag) process.exit(0);
const number = JSON.parse(fs.readFileSync("src-tauri/tauri.conf.json", "utf8")).version;
const base = tag.split(/[-+]/)[0];
if (base !== number) {
  console.error(`::error::The release v${tag} is version ${base}, but Cargo.toml and the tauri.conf.json files say ${number}: set them to ${base} first.`);
  process.exit(1);
}
const config = { version: tag, bundle: { windows: { wix: { version: base } }, macOS: { bundleVersion: base } } };
fs.writeFileSync("release-version.json", JSON.stringify(config));
console.log(`Building as ${tag}`);
