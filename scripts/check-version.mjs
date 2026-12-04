#!/usr/bin/env node
// Single source of truth check for release versioning.
//
// Usage:
//   node scripts/check-version.mjs          # package.json / tauri.conf.json / Cargo.toml agree
//   node scripts/check-version.mjs v0.1.0   # ... and the tag matches
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const pkg = JSON.parse(readFileSync(resolve(root, "package.json"), "utf8"));
const tauri = JSON.parse(readFileSync(resolve(root, "src-tauri/tauri.conf.json"), "utf8"));
const cargo = readFileSync(resolve(root, "Cargo.toml"), "utf8");
const workspaceVersion = cargo.match(/\[workspace\.package\][\s\S]*?^version\s*=\s*"([^"]+)"/m)?.[1];

const versions = {
  "package.json": pkg.version,
  "src-tauri/tauri.conf.json": tauri.version,
  "Cargo.toml [workspace.package]": workspaceVersion,
};

const expected = process.argv[2]?.replace(/^v/, "");
const errors = [];
for (const [file, version] of Object.entries(versions)) {
  if (!version) errors.push(`${file}: version not found`);
  else if (expected && version !== expected) {
    errors.push(`${file}: version ${version} does not match release ${expected}`);
  }
}
if (new Set(Object.values(versions)).size !== 1) {
  errors.push(`version mismatch: ${JSON.stringify(versions)}`);
}

if (errors.length) {
  console.error(errors.join("\n"));
  process.exit(1);
}
console.log(`version ok: v${Object.values(versions)[0]}`);
