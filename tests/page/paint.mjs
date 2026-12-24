export function opacities(page, selector) {
  return page.$$eval(selector, (els) =>
    els.map((el) => {
      let opacity = 1;
      for (let node = el; node; node = node.parentElement) opacity *= Number(getComputedStyle(node).opacity);
      return opacity;
    }),
  );
}

export function contrasts(page, selector, { ownText = false } = {}) {
  return page.evaluate(
    ({ sel, ownText: onlyText }) => {
      const rgba = (css) => css.match(/[\d.]+/g).map(Number);
      const channel = (v) => {
        const s = v / 255;
        return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
      };
      const luminance = ([r, g, b]) => 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
      const over = ([r, g, b, a = 1], under) => [r, g, b].map((c, i) => c * a + under[i] * (1 - a));
      const backdrop = (el) => {
        const chain = [];
        for (let node = el; node; node = node.parentElement) chain.unshift(node);
        return chain.reduce((under, node) => {
          const paint = rgba(getComputedStyle(node).backgroundColor);
          return paint.length === 4 && paint[3] === 0 ? under : over(paint, under);
        }, [255, 255, 255]);
      };
      const hasOwnText = (el) => [...el.childNodes].some((n) => n.nodeType === Node.TEXT_NODE && n.textContent.trim());
      return [...document.querySelectorAll(sel)]
        .filter((el) => el.offsetParent && (!onlyText || hasOwnText(el)))
        .map((el) => {
          let opacity = 1;
          for (let node = el; node; node = node.parentElement) opacity *= Number(getComputedStyle(node).opacity);
          const [r, g, b, a = 1] = rgba(getComputedStyle(el).color);
          const ground = backdrop(el);
          const shown = over([r, g, b, a * opacity], ground);
          const [light, dark] = [luminance(shown), luminance(ground)].sort((x, y) => y - x);
          return { text: el.textContent.trim(), ratio: (light + 0.05) / (dark + 0.05) };
        });
    },
    { sel: selector, ownText },
  );
}

export const textContrasts = (page, scope) => contrasts(page, `${scope}, ${scope} *`, { ownText: true });
