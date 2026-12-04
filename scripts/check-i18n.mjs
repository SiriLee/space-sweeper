#!/usr/bin/env node
// Fails if the locale catalogues and the ruleset drift apart, or if the
// generated rule metadata is stale. Run in CI and before release builds.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { parse } from "yaml";

const root = resolve(import.meta.dirname, "..");
const ruleset = parse(readFileSync(resolve(root, "rules.t1.yaml"), "utf8"));
const generated = JSON.parse(readFileSync(resolve(root, "src/generated/rules.json"), "utf8"));
const locales = ["zh-CN", "en-US"].map((name) => ({
  name,
  data: JSON.parse(readFileSync(resolve(root, `src/locales/${name}.json`), "utf8")),
}));

const errors = [];
const ids = ruleset.rules.map((rule) => rule.id);
const generatedIds = generated.rules.map((rule) => rule.id);
if (JSON.stringify(ids) !== JSON.stringify(generatedIds)) {
  errors.push("src/generated/rules.json is stale: run scripts/generate-rules.mjs");
}

const required = {
  skip: [
    "locked", "denied", "needs_admin", "owner_running", "reparse_point",
    "cloud_placeholder", "path_too_long", "io_error", "not_found", "protected",
    "cancelled", "root_missing",
  ],
  state: ["hit", "empty", "emptyPartial", "unscanned", "absent", "error", "cancelled"],
  settings: ["updates"],
  update: [
    "notChecked", "checking", "upToDate", "available", "downloading", "percent",
    "installing", "checkFailed", "installFailed", "checkNow", "install",
    "busyHint", "confirmTitle", "confirmBody", "notesLabel",
    "action", "percentShort", "downloadingShort", "installingShort", "failedShort",
    "notInstalled",
  ],
  errors: [
    "busy", "no_scan", "no_selection", "unknown_rule", "rules_invalid", "io_error",
    "internal", "platform", "scan_failed", "clean_failed", "settings_invalid",
    "not_windows", "cancelled", "unknown", "rules_error", "elevate_failed",
    "empty_selection", "paths_unavailable",
  ],
};

for (const { name, data } of locales) {
  for (const [section, keys] of Object.entries(required)) {
    for (const key of keys) {
      if (typeof data?.[section]?.[key] !== "string") {
        errors.push(`${name}: missing ${section}.${key}`);
      }
    }
  }
  for (const code of ["recycle_corrupt_items", "measure_logical_fallback", "resolution_error", "unknown"]) {
    if (typeof data?.ignored?.warnings?.[code] !== "string") {
      errors.push(`${name}: missing ignored.warnings.${code}`);
    }
  }
  const labels = data.rules ?? {};
  for (const id of ids) {
    if (typeof labels[id] !== "string" || labels[id].trim() === "") {
      errors.push(`${name}: missing rules.${id}`);
    }
  }
  for (const id of Object.keys(labels)) {
    if (!ids.includes(id)) errors.push(`${name}: unknown rule label ${id}`);
  }
  for (const pack of new Set(ruleset.rules.map((rule) => rule.pack))) {
    if (!data.packs?.[pack]) errors.push(`${name}: missing packs.${pack}`);
  }
  for (const domain of new Set(ruleset.rules.map((rule) => rule.domain))) {
    if (!data.domains?.[domain]) errors.push(`${name}: missing domains.${domain}`);
  }
}

if (errors.length) {
  console.error(errors.join("\n"));
  process.exit(1);
}
console.log(`i18n ok: ${ids.length} rules, ${locales.length} locales`);
