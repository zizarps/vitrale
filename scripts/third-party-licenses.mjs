// Writes the license texts of what one of our programs contains: its crates and,
// for the desktop application, its fonts and icons.
// Usage: node scripts/third-party-licenses.mjs <package> <output file>
import { execFileSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const [name, output] = process.argv.slice(2);
if (!name || !output) throw new Error("usage: third-party-licenses.mjs <package> <output>");

const run = (program, args) =>
  execFileSync(program, args, { encoding: "utf8", maxBuffer: 1 << 28 });
const target = run("rustc", ["-vV"]).match(/^host: (.+)$/m)[1];
const metadata = JSON.parse(
  run("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", target]),
);
const packages = new Map(metadata.packages.map((item) => [item.id, item]));
const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));

const pending = [metadata.packages.find((item) => item.name === name && !item.source).id];
const linked = new Set(pending);
while (pending.length) {
  for (const { pkg, dep_kinds } of nodes.get(pending.pop()).deps) {
    // A null kind is a normal dependency; the others are not distributed.
    if (!linked.has(pkg) && dep_kinds.some(({ kind }) => kind === null)) {
      linked.add(pkg);
      pending.push(pkg);
    }
  }
}

const sections = [];
const missing = [];
const list = [...linked]
  .map((id) => packages.get(id))
  .filter((item) => item.source)
  .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
for (const item of list) {
  const directory = dirname(item.manifest_path);
  const texts = readdirSync(directory, { withFileTypes: true })
    .filter((file) => file.isFile() && /^(licen[cs]e|copying|notice|unlicense)/i.test(file.name))
    .map((file) => readFileSync(join(directory, file.name), "utf8").trim());
  if (!texts.length) missing.push(`${item.name} ${item.version}`);
  sections.push(
    [
      `${item.name} ${item.version}`,
      `License: ${item.license ?? "see below"}`,
      `Authors: ${item.authors.join(", ") || "not stated"}`,
      `Source: ${item.repository ?? `https://crates.io/crates/${item.name}`}`,
      ...texts.map((text) => `\n${text}`),
    ].join("\n"),
  );
}
if (name === "optimizer-desktop") {
  const modules = join(import.meta.dirname, "../apps/desktop/node_modules");
  const read = (path) => readFileSync(join(modules, path), "utf8");
  for (const font of ["inter", "sora"]) {
    const { version } = JSON.parse(read(`@fontsource/${font}/package.json`));
    sections.push(`Font ${font} ${version}\n\n${read(`@fontsource/${font}/LICENSE`).trim()}`);
  }
  const { name: icons, author, license } = JSON.parse(read("@iconify-json/solar/info.json"));
  sections.push(
    [
      `${icons} icons`,
      `License: ${license.title}, ${license.url}`,
      `Authors: ${author.name}`,
      `Source: ${author.url}`,
      "Used without changes to the drawings.",
    ].join("\n"),
  );
}
mkdirSync(dirname(output), { recursive: true });
writeFileSync(output, sections.join(`\n\n${"=".repeat(78)}\n\n`) + "\n");
console.log(`${list.length} packages, ${missing.length} without a license file`);
if (missing.length) console.log(missing.join(", "));
