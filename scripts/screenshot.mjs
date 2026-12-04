#!/usr/bin/env node
// Captures the browser preview (mock backend) for docs and visual review.
// Usage: node scripts/screenshot.mjs [url] [--out dir]
import { existsSync, readdirSync } from "node:fs";
import { mkdir } from "node:fs/promises";
import { homedir } from "node:os";
import { resolve } from "node:path";
import { chromium } from "playwright-core";

const url = process.argv[2] ?? "http://127.0.0.1:4173/";
const outDir = resolve(process.argv[3] ?? "docs/assets");
function findChrome() {
  if (process.env.CHROME_PATH) return process.env.CHROME_PATH;
  const expected = chromium.executablePath();
  if (existsSync(expected)) return expected;
  // Playwright-core's expected revision may differ from the cached one.
  const cache =
    process.env.PLAYWRIGHT_BROWSERS_PATH ?? resolve(homedir(), ".cache", "ms-playwright");
  if (existsSync(cache)) {
    const candidates = readdirSync(cache)
      .filter((name) => name.startsWith("chromium-"))
      .sort()
      .reverse()
      .flatMap((name) => [
        resolve(cache, name, "chrome-linux64", "chrome"),
        resolve(cache, name, "chrome-linux", "chrome"),
      ]);
    const found = candidates.find((path) => existsSync(path));
    if (found) return found;
  }
  return expected;
}

const chrome = findChrome();

await mkdir(outDir, { recursive: true });
const browser = await chromium.launch({
  executablePath: chrome,
  args: ["--no-sandbox", "--disable-gpu"],
}).catch((error) => {
  console.error(
    `Cannot launch Chromium (${chrome}). Set CHROME_PATH to a Chromium/Chrome binary.`,
  );
  throw error;
});
const page = await browser.newPage({
  viewport: { width: 1207, height: 980 },
  deviceScaleFactor: 2,
  locale: "zh-CN",
  colorScheme: "light",
});

const errors = [];
page.on("pageerror", (error) => errors.push(String(error)));
page.on("console", (message) => {
  if (message.type() === "error") errors.push(message.text());
});

async function shot(name) {
  await page.waitForTimeout(350);
  await page.screenshot({ path: resolve(outDir, `${name}.png`) });
  console.log(`saved ${name}.png`);
}

async function waitForText(text, timeout = 15000) {
  await page.getByText(text, { exact: false }).first().waitFor({ timeout });
}

try {
  await page.goto(url, { waitUntil: "networkidle" });
  // The preview profile may retain a previous language/theme; start from a
  // deterministic Chinese light session, then switch to English + dark below.
  await page.evaluate(() => {
    localStorage.clear();
    localStorage.setItem(
      "space-sweeper.settings",
      JSON.stringify({
        language: "zh-CN",
        theme: "light",
        keepHistory: true,
        showSkipped: true,
      }),
    );
  });
  await page.reload({ waitUntil: "networkidle" });
  await waitForText("开始扫描");
  await shot("screenshot-idle");

  await page.getByRole("button", { name: /开始扫描/ }).click();
  await page.waitForTimeout(700);
  await shot("screenshot-scanning");

  await page.waitForFunction(
    () => {
      const text = document.body.innerText.toLowerCase();
      return text.includes("将清理") && !text.includes("正在扫描");
    },
    undefined,
    { timeout: 20000 },
  );
  await page.waitForTimeout(500);
  await shot("screenshot-results");

  // Expanded rule detail (Windows category) for the docs.
  const windowsRow = page.getByRole("button", { name: /Windows 系统/ }).first();
  if (await windowsRow.count()) {
    await windowsRow.scrollIntoViewIfNeeded();
    await windowsRow.click();
    await page.waitForTimeout(400);
    await shot("screenshot-expanded");
    await windowsRow.click();
    await page.waitForTimeout(300);
  }

  const settingsButton = page.getByRole("button", { name: /设置/ }).first();
  if (await settingsButton.count()) {
    await settingsButton.click();
    await page.waitForTimeout(500);
    await shot("screenshot-settings");
    await page.keyboard.press("Escape");
    await page.waitForTimeout(300);
  }

  // Confirm + summary flow (mock backend; never touches real files).
  const cleanButton = page.getByRole("button", { name: "清理", exact: true }).first();
  if (await cleanButton.count()) {
    await cleanButton.click();
    await page.waitForTimeout(400);
    await shot("screenshot-clean-dialog");
    const confirm = page.getByRole("button", { name: /开始清理/ }).first();
    if (await confirm.count()) {
      await confirm.click();
      await page.waitForTimeout(500);
      await shot("screenshot-cleaning");
      await page.waitForFunction(() => document.body.innerText.includes("清理完成"), undefined, {
        timeout: 20000,
      });
      await page.waitForTimeout(500);
      await shot("screenshot-summary");
    }
  }

  // English + dark variant via the persisted mock settings.
  await page.evaluate(() => {
    localStorage.setItem(
      "space-sweeper.settings",
      JSON.stringify({
        language: "en-US",
        theme: "dark",
        keepHistory: true,
        showSkipped: true,
      }),
    );
  });
  await page.reload({ waitUntil: "networkidle" });
  await page.getByRole("button", { name: /Scan (now|again)/ }).waitFor({ timeout: 10000 });
  await page.getByRole("button", { name: /Scan (now|again)/ }).click();
  await page.waitForFunction(
    () => {
      const text = document.body.innerText.toLowerCase();
      return text.includes("to clean") && !text.includes("scanning");
    },
    undefined,
    { timeout: 20000 },
  );
  await page.waitForTimeout(500);
  await shot("screenshot-results-dark-en");

  if (errors.length) {
    console.warn(`browser errors (${errors.length}):`);
    for (const error of errors.slice(0, 10)) console.warn(`  ${error}`);
  }
} finally {
  await browser.close();
}
