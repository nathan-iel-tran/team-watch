import { open } from "./browser.mjs";
import { serve } from "./chatrig.mjs";

export async function withServer(options, body) {
  const server = await serve(options);
  try {
    await body(server);
  } finally {
    await server.stop();
  }
}

export async function openPage(browser, server, size) {
  const opened = await open(browser, server.url, { ...size, cookies: server.cookies });
  await opened.page.waitForSelector('[data-conn="live"]');
  return opened;
}

export async function openChat(page, directory = "app") {
  await page.click("#chat-button");
  await page.waitForFunction(() => document.querySelectorAll("#chat-dir option").length > 2);
  await page.selectOption("#chat-dir", { label: directory });
}

export async function say(page, text) {
  await page.fill("#chat-prompt", text);
  await page.press("#chat-prompt", "Enter");
}

export const idle = (page) => page.waitForFunction(() => document.querySelector(".chat-status").dataset.busy === "false");
export const exits = (page, count) =>
  page.waitForFunction((n) => document.querySelectorAll(".chat-line.exit").length >= n, count);
export const texts = (page, selector) => page.$$eval(selector, (nodes) => nodes.map((n) => n.textContent));
