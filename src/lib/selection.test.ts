import { describe, expect, it } from "vitest";
import type { Pack, RuleScan } from "../types";
import {
  defaultSelection,
  groupByPack,
  isRuleCleanable,
  ownerProcessNames,
  packSelection,
  selectAll,
  selectionTotals,
  togglePack,
  toggleRule,
} from "./selection";

function rule(overrides: Partial<RuleScan> & { ruleId: string; pack: Pack }): RuleScan {
  const { ruleId, pack, ...rest } = overrides;
  return {
    ruleId,
    pack,
    domain: "A",
    scope: "user",
    executor: "file",
    ageDays: 7,
    state: "hit",
    bytes: 100,
    files: 2,
    dirs: 1,
    emptyDirs: 0,
    denied: 0,
    reparseSkipped: 0,
    protectedSkipped: 0,
    requiresAdmin: false,
    optIn: false,
    ownerRunning: null,
    resolved: [],
    newestWrite: null,
    elapsedMs: 1,
    error: null,
    ...rest,
  };
}

describe("isRuleCleanable", () => {
  it("accepts a normal hit", () => {
    expect(isRuleCleanable(rule({ ruleId: "A", pack: "core" }), false)).toBe(true);
  });

  it("rejects owner-running rules", () => {
    expect(
      isRuleCleanable(rule({ ruleId: "A", pack: "browser", ownerRunning: "chrome.exe" }), true),
    ).toBe(false);
  });

  it("rejects admin rules when not elevated", () => {
    const adminRule = rule({ ruleId: "A", pack: "core", requiresAdmin: true });
    expect(isRuleCleanable(adminRule, false)).toBe(false);
    expect(isRuleCleanable(adminRule, true)).toBe(true);
  });

  it("rejects unscanned, empty and zero-byte rules", () => {
    expect(isRuleCleanable(rule({ ruleId: "A", pack: "core", state: "unscanned" }), true)).toBe(false);
    expect(isRuleCleanable(rule({ ruleId: "B", pack: "core", state: "empty", bytes: 0 }), true)).toBe(false);
    expect(isRuleCleanable(rule({ ruleId: "C", pack: "core", bytes: 0 }), true)).toBe(false);
  });
});

describe("default selection", () => {
  it("selects only cleanable rules", () => {
    const rules = [
      rule({ ruleId: "HIT", pack: "core" }),
      rule({ ruleId: "RUNNING", pack: "browser", ownerRunning: "chrome.exe" }),
      rule({ ruleId: "ADMIN", pack: "core", requiresAdmin: true }),
      rule({ ruleId: "UNSCANNED", pack: "core", state: "unscanned", bytes: 0 }),
      rule({ ruleId: "EMPTY", pack: "dev", state: "empty", bytes: 0 }),
      rule({ ruleId: "DIAGNOSTIC", pack: "core", optIn: true }),
    ];
    const selection = defaultSelection({ rules, elevated: false });
    expect([...selection]).toEqual(["HIT"]);
  });

  it("keeps opt-in rules selectable but unselected by default", () => {
    const rules = [rule({ ruleId: "DUMP", pack: "core", optIn: true })];
    expect(defaultSelection({ rules, elevated: true }).size).toBe(0);
    expect(isRuleCleanable(rules[0], true)).toBe(true);
    expect(toggleRule(new Set(), rules[0], true).has("DUMP")).toBe(true);
    expect(selectAll(rules, true).has("DUMP")).toBe(true);
  });

  it("includes admin hits when elevated", () => {
    const rules = [rule({ ruleId: "ADMIN", pack: "core", requiresAdmin: true })];
    expect([...defaultSelection({ rules, elevated: true })]).toEqual(["ADMIN"]);
    expect(selectAll(rules, false).size).toBe(0);
    expect(selectAll(rules, true).size).toBe(1);
  });
});

describe("pack tri-state and toggling", () => {
  const rules = [
    rule({ ruleId: "CORE-1", pack: "core", bytes: 10 }),
    rule({ ruleId: "CORE-2", pack: "core", bytes: 20 }),
    rule({ ruleId: "CORE-RUN", pack: "core", ownerRunning: "chrome.exe" }),
    rule({ ruleId: "BROWSER-1", pack: "browser", bytes: 5 }),
  ];

  it("computes none, partial and all", () => {
    expect(packSelection(rules, new Set(), "core", false).state).toBe("none");
    expect(packSelection(rules, new Set(["CORE-1"]), "core", false).state).toBe("partial");
    expect(packSelection(rules, new Set(["CORE-1", "CORE-2"]), "core", false).state).toBe("all");
  });

  it("selects every cleanable rule in a pack and clears them again", () => {
    const selected = togglePack(rules, new Set(), "core", false);
    expect(selected.has("CORE-1")).toBe(true);
    expect(selected.has("CORE-2")).toBe(true);
    expect(selected.has("CORE-RUN")).toBe(false);

    const cleared = togglePack(rules, selected, "core", false);
    expect(cleared.has("CORE-1")).toBe(false);
    expect(cleared.has("CORE-2")).toBe(false);
  });

  it("ignores disabled rules in toggleRule", () => {
    const running = rules[2];
    const selected = toggleRule(new Set(), running, false);
    expect(selected.size).toBe(0);
    const hit = rules[0];
    expect(toggleRule(new Set(), hit, false).has("CORE-1")).toBe(true);
    expect(toggleRule(new Set(["CORE-1"]), hit, false).has("CORE-1")).toBe(false);
  });
});

describe("selection totals", () => {
  it("aggregates bytes and files for selected rules", () => {
    const rules = [
      rule({ ruleId: "A", pack: "core", bytes: 100, files: 2 }),
      rule({ ruleId: "B", pack: "core", bytes: 250, files: 7 }),
    ];
    expect(selectionTotals(rules, new Set(["A", "B"]))).toEqual({
      rules: 2,
      bytes: 350,
      files: 9,
    });
    expect(selectionTotals(rules, new Set(["B"]))).toEqual({
      rules: 1,
      bytes: 250,
      files: 7,
    });
  });
});

describe("groupByPack", () => {
  it("returns all six packs in canonical order with domains grouped and sorted", () => {
    const rules = [
      rule({ ruleId: "C1", pack: "core", domain: "B", bytes: 10 }),
      rule({ ruleId: "C2", pack: "core", domain: "A", bytes: 30 }),
      rule({ ruleId: "C3", pack: "core", domain: "A", bytes: 50 }),
      rule({ ruleId: "B1", pack: "browser", domain: "H", bytes: 5 }),
    ];
    const groups = groupByPack(rules);
    expect(groups.map((group) => group.pack)).toEqual([
      "core",
      "browser",
      "dev",
      "app",
      "cloud",
      "virt",
    ]);
    expect(groups[0].domains.map((domain) => domain.domain)).toEqual(["A", "B"]);
    expect(groups[0].domains[0].rules.map((item) => item.ruleId)).toEqual(["C3", "C2"]);
    expect(groups[0].bytes).toBe(90);
    expect(groups[2].rules).toEqual([]);
  });
});

describe("ownerProcessNames", () => {
  it("returns unique sorted process names", () => {
    const rules = [
      rule({ ruleId: "A", pack: "browser", ownerRunning: "chrome.exe" }),
      rule({ ruleId: "B", pack: "dev", ownerRunning: "Code.exe" }),
      rule({ ruleId: "C", pack: "browser", ownerRunning: "chrome.exe" }),
      rule({ ruleId: "D", pack: "cloud" }),
    ];
    expect(ownerProcessNames(rules)).toEqual(["chrome.exe", "Code.exe"]);
  });
});
