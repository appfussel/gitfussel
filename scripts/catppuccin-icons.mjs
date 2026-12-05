// Copies the file icons of a catppuccin/vscode-icons checkout into src/assets/file-icons
// and writes the lookup table src/lib/fileIcons.json.
//
//   node scripts/catppuccin-icons.mjs ../vscode-icons
//
// The icon associations are read as data from src/defaults/fileIcons.ts, not imported.

import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const source = process.argv[2];
if (!source) {
  console.error("usage: node scripts/catppuccin-icons.mjs <path to catppuccin/vscode-icons>");
  process.exit(1);
}

/** Turns the object literal of fileIcons.ts into JSON. */
function readAssociations(file) {
  const text = readFileSync(file, "utf8");
  const start = text.indexOf("{", text.indexOf("const fileIcons"));
  const end = text.indexOf("\n}\n", start);
  if (start < 0 || end < 0) throw new Error(`no fileIcons object in ${file}`);
  const json = text
    .slice(start, end + 2)
    .replace(/^\s*\/\/.*$/gm, "")
    .replace(/'([^'\\]*)'/g, (_, s) => JSON.stringify(s))
    .replace(/([{,]\s*)([A-Za-z_$][\w$]*)\s*:/g, '$1"$2":')
    .replace(/,(\s*[}\]])/g, "$1");
  return JSON.parse(json);
}

const root = resolve(import.meta.dirname, "..");
const target = join(root, "src/assets/file-icons");
const icons = join(source, "icons/css-variables");
const associations = readAssociations(join(source, "src/defaults/fileIcons.ts"));

const table = { extensions: {}, names: {} };
const used = new Set(["_file", "_folder", "_folder_open"]);
for (const [icon, { fileExtensions = [], fileNames = [] }] of Object.entries(associations)) {
  if (!fileExtensions.length && !fileNames.length) continue;
  used.add(icon);
  for (const ext of fileExtensions) table.extensions[ext.toLowerCase()] = icon;
  for (const name of fileNames) table.names[name.toLowerCase()] = icon;
}

rmSync(target, { recursive: true, force: true });
mkdirSync(target, { recursive: true });
for (const icon of used) {
  const svg = readFileSync(join(icons, `${icon}.svg`), "utf8").replaceAll("--vscode-ctp-", "--ctp-");
  writeFileSync(join(target, `${icon}.svg`), svg);
}
copyFileSync(join(source, "LICENSE"), join(target, "LICENSE"));
writeFileSync(join(root, "src/lib/fileIcons.json"), JSON.stringify(table) + "\n");
console.log(`${used.size} icons, ${Object.keys(table.extensions).length} extensions, ${Object.keys(table.names).length} file names`);
