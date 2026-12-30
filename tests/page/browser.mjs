import { chromium } from "playwright-core";
import { trackCoverage } from "./jscoverage.mjs";

export async function launch() {
  return chromium.launch(launchOptions(process.env));
}

export function launchOptions(env) {
  return env.TEAM_WATCH_CHROME ? { executablePath: env.TEAM_WATCH_CHROME } : {};
}

export async function open(
  browser,
  url,
  { width = 1280, height = 800, scheme = "dark", offline = false, fakeClock = false, timezoneId, cookies = [] } = {},
) {
  const context = await browser.newContext({
    viewport: { width, height },
    colorScheme: scheme,
    deviceScaleFactor: 1,
    ...(timezoneId ? { timezoneId } : {}),
  });
  if (cookies.length > 0) await context.addCookies(cookies);
  if (offline) await context.setOffline(true);
  const page = await context.newPage();
  const problems = [];
  page.on("console", (m) => m.type() === "error" && problems.push(`console: ${m.text()}`));
  page.on("pageerror", (e) => problems.push(`pageerror: ${e.message}`));
  page.on("dialog", (d) => {
    problems.push(`dialog: ${d.message()}`);
    d.dismiss();
  });
  await page.addInitScript(() => {
    window.__violations = [];
    document.addEventListener("securitypolicyviolation", (e) =>
      window.__violations.push(`${e.violatedDirective} ${e.blockedURI}`),
    );
  });
  if (fakeClock) await page.clock.install({ time: Date.now() });
  await trackCoverage(page, context);
  await page.goto(url);
  await page.waitForSelector("[data-conn]");
  return { page, context, problems, violations: () => page.evaluate(() => window.__violations) };
}

export async function settled(page) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForFunction(
    () => document.getAnimations().filter((a) => !a.effect?.target?.closest(".captains")).length === 0,
  );
}
