#!/usr/bin/env node
// Builds licenses/third-party.json: every npm production dependency and every Rust crate
// linked into the app, with the license text found in each package. The About screen shows it.
// Runs before `tauri build` (see tauri.conf.json beforeBuildCommand). Needs no network:
// it reads node_modules and the local cargo registry cache.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const OWN_CRATES = new Set(["vaulttasks-core", "vaulttasks"]);
const LICENSE_FILE = /^(licen[cs]e|copying|notice|unlicense)([-._].*)?$/i;

const texts = [];
const textIndex = new Map();
function addText(t) {
  const norm = t.replace(/\r\n/g, "\n").trim();
  if (!norm) return undefined;
  const h = createHash("sha256").update(norm).digest("hex");
  if (!textIndex.has(h)) {
    textIndex.set(h, texts.length);
    texts.push(norm);
  }
  return textIndex.get(h);
}

/** Concatenates all license-like files of a package directory. */
function licenseText(dir) {
  let files = [];
  try {
    files = readdirSync(dir, { withFileTypes: true })
      .filter((d) => d.isFile() && LICENSE_FILE.test(d.name))
      .map((d) => d.name)
      .sort();
  } catch {
    return undefined;
  }
  if (!files.length) return undefined;
  const body = files
    .map((f) => {
      const t = readFileSync(join(dir, f), "utf8").trim();
      return files.length > 1 ? `── ${f} ──\n${t}` : t;
    })
    .join("\n\n");
  return addText(body);
}

const run = (cmd, args) =>
  execFileSync(cmd, args, { cwd: root, encoding: "utf8", maxBuffer: 256 * 1024 * 1024, shell: process.platform === "win32" });

// ---------------------------------------------------------------- npm (production deps only)
const packages = [];
const npm = JSON.parse(run("pnpm", ["licenses", "list", "--prod", "--json"]));
for (const [license, list] of Object.entries(npm)) {
  for (const p of list) {
    if (p.name.startsWith("@types/")) continue; // type definitions are not shipped
    p.versions.forEach((version, i) => {
      packages.push({
        name: p.name,
        version,
        license: license === "Unknown" ? p.license ?? "Unknown" : license,
        ecosystem: "npm",
        repository: p.homepage,
        author: typeof p.author === "string" ? p.author : undefined,
        text: licenseText(p.paths[i] ?? p.paths[0]),
      });
    });
  }
}

// ---------------------------------------------------------------- cargo (normal deps reachable from the app)
const host = /host: (\S+)/.exec(run("rustc", ["-vV"]))?.[1];
const metaArgs = ["metadata", "--format-version", "1", "--locked"];
if (host) metaArgs.push("--filter-platform", process.env.TAURI_ENV_TARGET_TRIPLE || host);
const meta = JSON.parse(run("cargo", metaArgs));
const byId = new Map(meta.packages.map((p) => [p.id, p]));
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
const app = meta.packages.find((p) => p.name === "vaulttasks");
const seen = new Set();
const stack = [app.id];
while (stack.length) {
  const id = stack.pop();
  if (seen.has(id)) continue;
  seen.add(id);
  for (const d of nodes.get(id)?.deps ?? []) {
    // Only dependencies that end up in the binary (not build scripts or dev/test-only).
    if (d.dep_kinds.some((k) => k.kind === null)) stack.push(d.pkg);
  }
}
for (const id of seen) {
  const p = byId.get(id);
  if (!p || OWN_CRATES.has(p.name)) continue;
  packages.push({
    name: p.name,
    version: p.version,
    license: p.license ?? (p.license_file ? `파일: ${p.license_file}` : "Unknown"),
    ecosystem: "cargo",
    repository: p.repository ?? undefined,
    author: p.authors?.length ? p.authors.join(", ") : undefined,
    text: licenseText(dirname(p.manifest_path)),
  });
}

packages.sort((a, b) => a.ecosystem.localeCompare(b.ecosystem) || a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
const out = { generatedAt: new Date().toISOString(), packages, texts };
mkdirSync(join(root, "licenses"), { recursive: true });
writeFileSync(join(root, "licenses", "third-party.json"), JSON.stringify(out));
const missing = packages.filter((p) => p.text === undefined).length;
console.log(`third-party.json: 패키지 ${packages.length}개, 라이선스 전문 ${texts.length}종 (전문 없음 ${missing}개)`);
