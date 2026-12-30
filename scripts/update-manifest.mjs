// Writes the file that installed applications read to find a new version.
// Usage: node scripts/update-manifest.mjs <version> <directory with the packages> <output file>
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";

const [version, directory, output] = process.argv.slice(2);
if (!version || !directory || !output) {
  throw new Error("usage: update-manifest.mjs <version> <directory> <output>");
}

const files = readdirSync(directory, { recursive: true });
const platforms = {};
for (const [platform, ending] of [
  ["windows-x86_64-nsis", "-setup.exe"],
  ["linux-x86_64-appimage", ".AppImage"],
]) {
  const found = files.filter((file) => file.endsWith(`${ending}.sig`));
  if (found.length !== 1) throw new Error(`${platform}: ${found.length} signatures, expected 1`);
  const name = basename(found[0], ".sig");
  platforms[platform] = {
    url: `https://github.com/zizarps/vitrale/releases/download/v${version}/${encodeURIComponent(name)}`,
    signature: readFileSync(join(directory, found[0]), "utf8").trim(),
  };
}
const manifest = { version, pub_date: new Date().toISOString(), platforms };
writeFileSync(output, `${JSON.stringify(manifest, null, 2)}\n`);
