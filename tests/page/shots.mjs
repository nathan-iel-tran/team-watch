import { mkdirSync, realpathSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, open, settled } from "./browser.mjs";
import { snapshot } from "./fixtures.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");

export const SIZES = {
  mobile: { width: 390, height: 844 },
  desktop: { width: 1280, height: 800 },
};

export async function shoot(dir, scenario = "healthy") {
  mkdirSync(dir, { recursive: true });
  const { url } = snapshot(scenario);
  const browser = await launch();
  try {
    const files = [];
    for (const [name, size] of Object.entries(SIZES)) {
      const { page, context } = await open(browser, url, size);
      await settled(page);
      const file = join(dir, `${scenario}-${name}.png`);
      await page.screenshot({ path: file, fullPage: true });
      await context.close();
      files.push(file);
    }
    return files;
  } finally {
    await browser.close();
  }
}

if (realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))) {
  const dir = resolve(process.argv[2] ?? join(root, "target", "shots"));
  const scenario = process.argv[3] ?? "healthy";
  for (const file of await shoot(dir, scenario)) console.log(file);
}
