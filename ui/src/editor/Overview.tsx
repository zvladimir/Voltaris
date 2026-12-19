import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import type { OpResult, Project } from "../ipc";
import { severities } from "./sync";
import { type View, viewBox } from "./window";

const KIND_COLOR: Record<string, string> = {
  Source: "#3b82f6",
  Converter: "#8b5cf6",
  Load: "#10b981",
  Cable: "#9ca3af",
  Oring: "#f59e0b",
  HotSwap: "#06b6d4",
  Custom: "#ec4899",
  Junction: "#6b7280",
};

/**
 * A big scheme seen from far: every block a small box and every wire a line, drawn on one canvas
 * (a DOM element per block is what made such schemes freeze). Blocks and wires come back as
 * ordinary elements once few enough are in view. It draws what is in view only and takes no
 * mouse events, so the canvas below still pans and zooms.
 */
export default function Overview(
  { project, view, result, inView }: {
    project: Project;
    view: View;
    result: OpResult | null | undefined;
    inView: number;
  },
) {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const c = canvas.current;
    if (!c) return;
    const frame = requestAnimationFrame(() => {
      const ratio = window.devicePixelRatio || 1;
      c.width = Math.round(view.width * ratio);
      c.height = Math.round(view.height * ratio);
      const g = c.getContext("2d");
      if (!g) return;
      g.setTransform(ratio, 0, 0, ratio, 0, 0);
      g.clearRect(0, 0, view.width, view.height);
      const box = viewBox(view, 0.02);
      const at = (id: string) => {
        const p = project.layout[id];
        return p ? { x: p.x ?? 0, y: p.y ?? 0 } : null;
      };
      const screen = (x: number, y: number) =>
        [
          x * view.zoom + view.x,
          y * view.zoom + view.y,
        ] as const;
      const w = Math.max(2, 160 * view.zoom);
      const h = Math.max(2, 90 * view.zoom);
      // Wires first, from the middle of one block to the middle of the other.
      g.strokeStyle = "rgba(120, 130, 150, 0.45)";
      g.lineWidth = 1;
      g.beginPath();
      for (const wire of project.wires) {
        const a = at(wire.from.block);
        const b = at(wire.to.block);
        if (!a || !b) continue;
        if (
          Math.max(a.x, b.x) < box.left || Math.min(a.x, b.x) > box.right ||
          Math.max(a.y, b.y) < box.top || Math.min(a.y, b.y) > box.bottom
        ) continue;
        const [x1, y1] = screen(a.x + 80, a.y + 45);
        const [x2, y2] = screen(b.x + 80, b.y + 45);
        g.moveTo(x1, y1);
        g.lineTo(x2, y2);
      }
      g.stroke();
      const worst = severities(result?.diagnostics);
      g.strokeStyle = "rgba(15, 17, 21, 0.75)";
      for (const block of project.blocks) {
        const p = at(block.id);
        if (!p) continue;
        if (
          p.x > box.right || p.y > box.bottom || p.x < box.left - 220 ||
          p.y < box.top - 130
        ) continue;
        const bad = worst.get(block.id);
        g.fillStyle = bad === "error"
          ? "#ef4444"
          : bad === "warning"
          ? "#f59e0b"
          : block.enabled === false
          ? "#475569"
          : KIND_COLOR[block.kind] ?? "#9ca3af";
        const [x, y] = screen(p.x, p.y);
        g.fillRect(x, y, w, h);
        // A dark edge keeps neighbouring blocks apart (and a block from its wires).
        if (w >= 6) g.strokeRect(x + 0.5, y + 0.5, w - 1, h - 1);
      }
    });
    return () => cancelAnimationFrame(frame);
  }, [project, view, result]);

  return (
    <>
      <canvas
        ref={canvas}
        className="overview"
        style={{ width: view.width, height: view.height }}
        aria-hidden="true"
      />
      <div className="overview-hint">
        {t("editor.overview", { count: inView })}
      </div>
    </>
  );
}
