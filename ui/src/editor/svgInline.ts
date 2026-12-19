// A picture of the page (html-to-image) does not carry the styles that CSS classes give to SVG
// elements: wires lose their colour and width, junction dots turn black. For the time of the shot
// the computed values are written into the elements themselves; `undo` puts everything back.

const PROPS = [
  "fill",
  "fill-opacity",
  "stroke",
  "stroke-width",
  "stroke-dasharray",
  "stroke-linecap",
  "stroke-linejoin",
  "stroke-opacity",
  "opacity",
];

export function inlineSvgStyles(root: HTMLElement): () => void {
  const saved: [Element, string | null][] = [];
  for (const el of root.querySelectorAll("svg path, svg circle, svg rect, svg line, svg polyline")) {
    saved.push([el, el.getAttribute("style")]);
    const computed = getComputedStyle(el);
    for (const p of PROPS) {
      (el as SVGElement).style.setProperty(p, computed.getPropertyValue(p));
    }
  }
  return () => {
    for (const [el, style] of saved) {
      if (style === null) el.removeAttribute("style");
      else el.setAttribute("style", style);
    }
  };
}
