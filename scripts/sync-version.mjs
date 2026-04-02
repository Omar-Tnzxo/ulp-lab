/**
 * Syncs version across package.json, src-tauri/Cargo.toml, and src-tauri/tauri.conf.json
 * Usage: node scripts/sync-version.mjs <semver>
 * Example: node scripts/sync-version.mjs 0.2.0
 */
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = dirname(fileURLToPath(import.meta.url));
const root = join(__dirname, "..");

const version = process.argv[2];
if (!version || !/^\d+\.\d+\.\d+/.test(version)) {
  console.error("Usage: node scripts/sync-version.mjs <semver>");
  console.error("Example: node scripts/sync-version.mjs 0.2.0");
  process.exit(1);
}

const pkgPath = join(root, "package.json");
const pkg = JSON.parse(readFileSync(pkgPath, "utf8"));
pkg.version = version;
writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + "\n", "utf8");
console.log("Updated package.json version:", version);

const cargoPath = join(root, "src-tauri", "Cargo.toml");
let cargo = readFileSync(cargoPath, "utf8");
cargo = cargo.replace(/^version = "[^"]+"/m, `version = "${version}"`);
writeFileSync(cargoPath, cargo, "utf8");
console.log("Updated src-tauri/Cargo.toml version:", version);

const tauriConfPath = join(root, "src-tauri", "tauri.conf.json");
let tauriConf = readFileSync(tauriConfPath, "utf8");
tauriConf = tauriConf.replace(/"version":\s*"[^"]*"/, `"version": "${version}"`);
writeFileSync(tauriConfPath, tauriConf, "utf8");
console.log("Updated src-tauri/tauri.conf.json version:", version);

console.log("Done.");
