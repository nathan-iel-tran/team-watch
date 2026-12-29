import assert from "node:assert/strict";
import { open } from "./browser.mjs";
import { Fake } from "./fake.mjs";

export const selected = (page) => page.$$eval('[data-job][data-selected="true"]', (e) => [...new Set(e.map((x) => x.dataset.job))]);
export const panelText = (page) => page.textContent("#panel");
export const pressed = (page) =>
  page.$$eval("[data-job]", (e) => ({
    on: [...new Set(e.filter((x) => x.getAttribute("aria-pressed") === "true").map((x) => x.dataset.job))],
    unset: e.filter((x) => !["true", "false"].includes(x.getAttribute("aria-pressed"))).length,
  }));

export async function serving(browser, start, body) {
  const fake = new Fake("manual", start);
  const port = await fake.listen();
  const { page, context } = await open(browser, `http://127.0.0.1:${port}/`);
  try {
    await page.waitForSelector('[data-conn="live"]');
    await body({ page, fake });
  } finally {
    await context.close();
    await fake.stop();
  }
}

export async function push(page, fake, next, shipped) {
  fake.send({ ...next, today: { ...next.today, shipped } });
  await page.waitForFunction(
    (n) => document.querySelector('[data-foot="today"]').textContent.includes(`Today ${n} shipped`),
    shipped,
    { timeout: 10000 },
  );
}

export async function opens(context, page, action) {
  await context.route("https://github.com/**", (route) => route.fulfill({ body: "ok", contentType: "text/html" }));
  const opened = context.waitForEvent("page");
  await action();
  const popup = await opened;
  const url = popup.url();
  await popup.close();
  return url;
}

export const targets = (page) =>
  page.$$eval(".board [data-job], .board .more", (nodes) =>
    nodes.map((n) => (n.dataset.job ? `[data-job="${n.dataset.job}"]` : `[data-more="${n.dataset.more}"]`)),
  );

export const clearance = (page, selector) =>
  page.evaluate((sel) => {
    const node = document.querySelector(sel);
    const own = node.getBoundingClientRect();
    const block = (node.closest(".unit, .need") ?? node).getBoundingClientRect();
    const sheet = document.querySelector("#panel").getBoundingClientRect();
    const hit = document.elementFromPoint(own.left + own.width / 2, own.top + own.height / 2);
    return { top: block.top, bottom: block.bottom, sheetTop: sheet.top, covered: !node.contains(hit) };
  }, selector);

export function assertClear(sel, got) {
  assert.ok(got.top >= 0, `${sel} starts above the viewport (${got.top})`);
  assert.ok(got.bottom <= got.sheetTop, `${sel} ends at ${got.bottom}, under the sheet that starts at ${got.sheetTop}`);
}

export const focusedBoardControl = (page) =>
  page.evaluate(() => {
    const a = document.activeElement;
    if (!a.matches(".board [data-job], .board [data-more]")) return null;
    return a.dataset.job ? `[data-job="${a.dataset.job}"]` : `[data-more="${a.dataset.more}"]`;
  });


export const reached = (page, sel) =>
  sel.startsWith("[data-more")
    ? page.$$eval("#panel [data-list-job]", (e) => e.length > 0)
    : page.$$eval(`${sel}[data-selected="true"]`, (e) => e.length === 1);


export const active = (page) =>
  page.evaluate(() => {
    const a = document.activeElement;
    if (a === document.body) return "body";
    if (a.dataset.job) return `job ${a.dataset.job}`;
    if (a.dataset.more) return `more ${a.dataset.more}`;
    return a.id || `${a.tagName.toLowerCase()}.${a.className}`;
  });
