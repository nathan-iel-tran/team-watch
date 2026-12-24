export function opacities(page, selector) {
  return page.$$eval(selector, (els) =>
    els.map((el) => {
      let opacity = 1;
      for (let node = el; node; node = node.parentElement) opacity *= Number(getComputedStyle(node).opacity);
      return opacity;
    }),
  );
}

export function contrasts(page, selector) {
  return page.evaluate((sel) => {
    const rgba = (css) => css.match(/[\d.]+/g).map(Number);
    const channel = (v) => {
      const s = v / 255;
      return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
    };
    const luminance = ([r, g, b]) => 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
    const ground = rgba(getComputedStyle(document.querySelector(".app")).backgroundColor);
    return [...document.querySelectorAll(sel)]
      .filter((el) => el.offsetParent)
      .map((el) => {
        let opacity = 1;
        for (let node = el; node; node = node.parentElement) opacity *= Number(getComputedStyle(node).opacity);
        const [r, g, b, a = 1] = rgba(getComputedStyle(el).color);
        const alpha = a * opacity;
        const shown = [r, g, b].map((c, i) => c * alpha + ground[i] * (1 - alpha));
        const [light, dark] = [luminance(shown), luminance(ground)].sort((x, y) => y - x);
        return { text: el.textContent, ratio: (light + 0.05) / (dark + 0.05) };
      });
  }, selector);
}
