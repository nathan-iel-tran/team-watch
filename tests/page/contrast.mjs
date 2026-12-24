export function measureText() {
  const clear = { r: 0, g: 0, b: 0, a: 0 };

  function parse(value) {
    const rgb = /^rgba?\(([^)]+)\)$/.exec(value);
    const srgb = /^color\(srgb ([^)]+)\)$/.exec(value);
    if (!rgb && !srgb) throw new Error(`unsupported colour ${value}`);
    const parts = (rgb ?? srgb)[1].split(/[\s,/]+/).filter(Boolean).map(Number);
    const scale = rgb ? 1 : 255;
    return { r: parts[0] * scale, g: parts[1] * scale, b: parts[2] * scale, a: parts.length > 3 ? parts[3] : 1 };
  }

  function over(top, bottom) {
    const a = top.a + bottom.a * (1 - top.a);
    if (a === 0) return clear;
    const mix = (t, b) => (t * top.a + b * bottom.a * (1 - top.a)) / a;
    return { r: mix(top.r, bottom.r), g: mix(top.g, bottom.g), b: mix(top.b, bottom.b), a };
  }

  function flatten(chain, ink) {
    const groups = [{ pixel: { r: 255, g: 255, b: 255, a: 1 }, alpha: 1 }];
    for (const node of chain) {
      const style = getComputedStyle(node);
      const alpha = Number(style.opacity);
      if (alpha < 1) groups.push({ pixel: clear, alpha });
      const top = groups[groups.length - 1];
      top.pixel = over(parse(style.backgroundColor), top.pixel);
    }
    if (ink) groups[groups.length - 1].pixel = over(ink, groups[groups.length - 1].pixel);
    while (groups.length > 1) {
      const group = groups.pop();
      const parent = groups[groups.length - 1];
      parent.pixel = over({ ...group.pixel, a: group.pixel.a * group.alpha }, parent.pixel);
    }
    return groups[0].pixel;
  }

  function luminance({ r, g, b }) {
    const lin = (v) => {
      const c = v / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    };
    return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
  }

  function ratio(a, b) {
    const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
    return (hi + 0.05) / (lo + 0.05);
  }

  function drawn(node) {
    const range = document.createRange();
    range.selectNodeContents(node);
    return [...range.getClientRects()].some((r) => r.width > 0 && r.height > 0);
  }

  function label(element) {
    const own = element.dataset.station ?? element.dataset.return ?? element.dataset.meta ?? element.dataset.foot;
    return `${element.tagName.toLowerCase()}${element.className ? `.${String(element.className).trim().replace(/\s+/g, ".")}` : ""}${own ? `[${own}]` : ""}`;
  }

  const found = [];
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = node.textContent.trim();
    const element = node.parentElement;
    if (!text || ["SCRIPT", "STYLE", "TITLE"].includes(element.tagName)) continue;
    const style = getComputedStyle(element);
    if (style.visibility !== "visible" || !drawn(node)) continue;
    const chain = [];
    for (let up = element; up; up = up.parentElement) chain.unshift(up);
    const bg = flatten(chain);
    const fg = flatten(chain, parse(style.color));
    const size = parseFloat(style.fontSize);
    const large = size >= 24 || (size >= 18.66 && Number(style.fontWeight) >= 700);
    found.push({
      text: text.slice(0, 40),
      where: label(element),
      ratio: ratio(fg, bg),
      need: large ? 3 : 4.5,
    });
  }
  for (const input of document.querySelectorAll("input[placeholder]")) {
    if (input.value || getComputedStyle(input).visibility !== "visible" || input.getClientRects().length === 0) continue;
    const holder = getComputedStyle(input, "::placeholder");
    const chain = [];
    for (let up = input; up; up = up.parentElement) chain.unshift(up);
    const ink = parse(holder.color);
    const size = parseFloat(holder.fontSize);
    found.push({
      text: input.placeholder.slice(0, 40),
      where: "input::placeholder",
      ratio: ratio(flatten(chain, { ...ink, a: ink.a * Number(holder.opacity) }), flatten(chain)),
      need: size >= 24 ? 3 : 4.5,
    });
  }
  return found;
}
