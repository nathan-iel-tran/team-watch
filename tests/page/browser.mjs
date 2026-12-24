import { chromium } from "playwright-core";

export async function launch() {
  const executablePath = process.env.TEAM_WATCH_CHROME;
  return chromium.launch(executablePath ? { executablePath } : { channel: "chrome" });
}

export async function open(
  browser,
  url,
  { width = 1280, height = 800, scheme = "dark", offline = false, fakeClock = false } = {},
) {
  const context = await browser.newContext({
    viewport: { width, height },
    colorScheme: scheme,
    deviceScaleFactor: 1,
  });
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
  await page.goto(url);
  await page.waitForSelector("[data-conn]");
  return { page, context, problems, violations: () => page.evaluate(() => window.__violations) };
}

export async function settled(page) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForFunction(() => document.getAnimations().length === 0);
}
