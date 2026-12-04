import type { Pack, RuleScan, ScanReport } from "../types";
import { domainRank, PACK_ORDER } from "./order";

export type TriState = "all" | "partial" | "none";

export function isRuleCleanable(rule: RuleScan, elevated: boolean): boolean {
  if (rule.state !== "hit" || rule.bytes <= 0) return false;
  if (rule.ownerRunning) return false;
  if (rule.requiresAdmin && !elevated) return false;
  return true;
}

export function isRuleDisabled(rule: RuleScan, elevated: boolean): boolean {
  return !isRuleCleanable(rule, elevated);
}

export function defaultSelection(
  report: Pick<ScanReport, "rules" | "elevated">,
): Set<string> {
  const selection = new Set<string>();
  for (const rule of report.rules) {
    // Diagnostic/sensitive rules stay cleanable but require an explicit click.
    if (!rule.optIn && isRuleCleanable(rule, report.elevated)) {
      selection.add(rule.ruleId);
    }
  }
  return selection;
}

export function toggleRule(
  selection: ReadonlySet<string>,
  rule: RuleScan,
  elevated: boolean,
): Set<string> {
  const next = new Set(selection);
  if (!isRuleCleanable(rule, elevated)) return next;
  if (next.has(rule.ruleId)) next.delete(rule.ruleId);
  else next.add(rule.ruleId);
  return next;
}

export function selectAll(rules: readonly RuleScan[], elevated: boolean): Set<string> {
  const selection = new Set<string>();
  for (const rule of rules) {
    if (isRuleCleanable(rule, elevated)) selection.add(rule.ruleId);
  }
  return selection;
}

export interface PackSelection {
  state: TriState;
  selectableCount: number;
  selectedCount: number;
}

export function packSelection(
  rules: readonly RuleScan[],
  selection: ReadonlySet<string>,
  pack: Pack,
  elevated: boolean,
): PackSelection {
  let selectableCount = 0;
  let selectedCount = 0;
  for (const rule of rules) {
    if (rule.pack !== pack || !isRuleCleanable(rule, elevated)) continue;
    selectableCount += 1;
    if (selection.has(rule.ruleId)) selectedCount += 1;
  }
  const state: TriState =
    selectedCount === 0 ? "none" : selectedCount === selectableCount ? "all" : "partial";
  return { state, selectableCount, selectedCount };
}

export function togglePack(
  rules: readonly RuleScan[],
  selection: ReadonlySet<string>,
  pack: Pack,
  elevated: boolean,
): Set<string> {
  const summary = packSelection(rules, selection, pack, elevated);
  const next = new Set(selection);
  if (summary.state === "all") {
    for (const rule of rules) {
      if (rule.pack === pack) next.delete(rule.ruleId);
    }
    return next;
  }
  for (const rule of rules) {
    if (rule.pack === pack && isRuleCleanable(rule, elevated)) next.add(rule.ruleId);
  }
  return next;
}

export interface SelectionTotals {
  rules: number;
  bytes: number;
  files: number;
}

export function selectionTotals(
  rules: readonly RuleScan[],
  selection: ReadonlySet<string>,
): SelectionTotals {
  let bytes = 0;
  let files = 0;
  let count = 0;
  for (const rule of rules) {
    if (!selection.has(rule.ruleId)) continue;
    count += 1;
    bytes += rule.bytes;
    files += rule.files;
  }
  return { rules: count, bytes, files };
}

export interface DomainGroup {
  domain: string;
  rules: RuleScan[];
  bytes: number;
  files: number;
}

export interface PackGroup {
  pack: Pack;
  rules: RuleScan[];
  domains: DomainGroup[];
  bytes: number;
  files: number;
}

/**
 * Groups rules by pack and domain using the canonical orders, sorting rules by
 * reclaimable size (design.md §4.6) and always returning every pack.
 */
export function groupByPack(rules: readonly RuleScan[]): PackGroup[] {
  const byPack = new Map<Pack, RuleScan[]>();
  for (const pack of PACK_ORDER) byPack.set(pack, []);
  for (const rule of rules) {
    const bucket = byPack.get(rule.pack);
    if (bucket) bucket.push(rule);
  }

  return PACK_ORDER.map((pack) => {
    const packRules = (byPack.get(pack) ?? []).slice();
    const domainMap = new Map<string, RuleScan[]>();
    for (const rule of packRules) {
      const list = domainMap.get(rule.domain) ?? [];
      list.push(rule);
      domainMap.set(rule.domain, list);
    }
    const domains: DomainGroup[] = [...domainMap.entries()]
      .sort(([a], [b]) => domainRank(a) - domainRank(b) || a.localeCompare(b))
      .map(([domain, list]) => {
        const sorted = list
          .slice()
          .sort((a, b) => b.bytes - a.bytes || a.ruleId.localeCompare(b.ruleId));
        return {
          domain,
          rules: sorted,
          bytes: sorted.reduce((sum, rule) => sum + rule.bytes, 0),
          files: sorted.reduce((sum, rule) => sum + rule.files, 0),
        };
      });
    return {
      pack,
      rules: packRules,
      domains,
      bytes: packRules.reduce((sum, rule) => sum + rule.bytes, 0),
      files: packRules.reduce((sum, rule) => sum + rule.files, 0),
    };
  });
}

export function ownerProcessNames(rules: readonly RuleScan[]): string[] {
  const names = new Set<string>();
  for (const rule of rules) {
    if (rule.ownerRunning) names.add(rule.ownerRunning);
  }
  return [...names].sort((a, b) => a.localeCompare(b, undefined, { sensitivity: "base" }));
}
