#!/usr/bin/env node
// Regenerate src/generated/rules.json from the authoritative YAML.
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { parse } from "yaml";

const root = resolve(import.meta.dirname, "..");
const ruleset = parse(readFileSync(resolve(root, "rules.t1.yaml"), "utf8"));
const out = {
  version: ruleset.version,
  rules: ruleset.rules.map((rule) => ({
    id: rule.id,
    pack: rule.pack,
    domain: rule.domain,
    scope: rule.scope,
    executor: rule.executor,
    ageDays: rule.age_days,
    paths: rule.paths,
    keep: rule.keep ?? [],
    ownerProcess: rule.owner_process ?? [],
    requiresAdmin: rule.scope === "machine",
    optIn: rule.opt_in === true,
  })),
};
writeFileSync(resolve(root, "src/generated/rules.json"), `${JSON.stringify(out, null, 2)}\n`);
console.log(`wrote ${out.rules.length} rules`);
