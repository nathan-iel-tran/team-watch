export const text = (page, selector) => page.textContent(selector);
export const rows = (page) =>
  page.$$eval('[data-station="needs_you"] .need', (els) =>
    els.map((e) => ({
      job: e.querySelector("[data-job]").dataset.job,
      title: e.querySelector(".need-title")?.textContent ?? null,
      reason: e.querySelector(".reason")?.textContent ?? null,
    })),
  );
export const focused = (page) =>
  page.evaluate(() => {
    const a = document.activeElement;
    return a.dataset.job ? `job ${a.dataset.job}` : a.id || a.tagName.toLowerCase();
  });
