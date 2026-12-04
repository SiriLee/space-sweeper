import type { TFunction } from "i18next";
import { describe, expect, it } from "vitest";
import i18n from "../locales";
import { countLabel } from "./i18n-format";

const t = i18n.t.bind(i18n) as TFunction;

describe("countLabel", () => {
  it("uses explicit English singular and plural forms", () => {
    expect(countLabel(t, "en-US", "files", 1)).toBe("1 file");
    expect(countLabel(t, "en-US", "files", 2)).toBe("2 files");
    expect(countLabel(t, "en-US", "files", 75780)).toBe("75,780 files");
    expect(countLabel(t, "en-US", "items", 1)).toBe("1 item");
    expect(countLabel(t, "en-US", "rules", 1)).toBe("1 rule");
    expect(countLabel(t, "en-US", "days", 1)).toBe("1 day");
  });

  it("keeps Chinese measure words", () => {
    expect(countLabel(t, "zh-CN", "files", 1)).toBe("1 个文件");
    expect(countLabel(t, "zh-CN", "folders", 2)).toBe("2 个文件夹");
  });

  it("ships the elevate_failed error code in both locales", () => {
    expect(i18n.getResource("en-US", "translation", "errors.elevate_failed")).toBeTruthy();
    expect(i18n.getResource("zh-CN", "translation", "errors.elevate_failed")).toBeTruthy();
  });
});
