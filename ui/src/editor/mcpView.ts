// Test and automation requests of the agent (MCP `ui_view`, `ui_benchmark`) as far as the canvas
// is concerned. They are not part of the editor's own work, so they live here and use the
// viewport only through `ViewportControls`.

import { type RefObject, useEffect } from "react";
import { log } from "../diag";
import { exportTo } from "../exporter";
import { onMcpBenchmark, onMcpView } from "../ipc";
import { useSettings } from "../settings";
import { useStore } from "../store";
import { frameStats, runFrames } from "./benchmark";
import type { TipAt } from "./BlockTip";
import { parseShow } from "./showCommand";
import type { ViewportControls } from "./useViewport";

/** Handles `ui_view`: show the whole scheme, or a point of it at a zoom (for photographs). */
export function useMcpView(
  controls: ViewportControls,
  area: RefObject<HTMLDivElement | null>,
  setTip: (tip: TipAt | null) => void,
) {
  useEffect(() => {
    let off: (() => void) | null = null;
    void onMcpView((req) => {
      const command = req.show == null ? null : parseShow(req.show);
      const hasView = req.zoom != null || req.x != null || req.y != null;
      switch (command?.kind) {
        case "tip": {
          // The card over a block, as if the pointer rested on it (for screenshots).
          const b = controls.project()?.blocks.find((x) =>
            x.name === command.block || x.id === command.block
          );
          const el = b &&
            document.querySelector<HTMLElement>(`.react-flow__node[data-id="${b.id}"]`);
          const field = area.current;
          if (b && el && field) {
            const r = el.getBoundingClientRect();
            const f = field.getBoundingClientRect();
            setTip({
              id: b.id,
              x: r.left - f.left,
              y: r.top - f.top,
              w: r.width,
              h: r.height,
              fw: f.width,
              fh: f.height,
            });
          }
          return;
        }
        case "close-window":
          // What the cross of the window does (a request that the close guard may refuse).
          void import("@tauri-apps/api/window").then((m) => m.getCurrentWindow().close());
          return;
        case "more":
          // Opens the "more buttons" menu of the top bar (for looking at it).
          document.querySelector<HTMLElement>(".overflow-more > button")?.click();
          return;
        case "export":
          useStore.getState().setExportOpen(true);
          return;
        case "export-to": {
          // An export straight to a file, for tests of the window.
          const page = controls.project()?.pages[0];
          void exportTo(command.path, {
            area: command.which === "page" && page
              ? { kind: "page", id: page.id }
              : { kind: "all" },
            format: command.path.toLowerCase().endsWith(".svg") ? "svg" : "png",
            scale: command.scale,
          }).catch((e) => log("error", { where: "export", text: String(e) }));
          return;
        }
        case "panel":
          useStore.getState().setExportOpen(false);
          useSettings.getState().setOpen(command.settings);
          if (!hasView && req.select == null) return;
          break;
      }
      controls.takeOver();
      if (req.select != null) {
        const b = controls.project()?.blocks.find((x) =>
          x.name === req.select || x.id === req.select
        );
        if (b) useStore.getState().setSelection([b.id], []);
        if (!hasView) return;
      }
      if (!hasView) {
        controls.fitScheme({ padding: 0.15 });
        return;
      }
      const { width, height } = controls.size();
      const zoom = req.zoom ?? 1;
      controls.moveTo({
        x: width / 2 - (req.x ?? 0) * zoom,
        y: height / 2 - (req.y ?? 0) * zoom,
        zoom,
      });
    }).then((fn) => (off = fn));
    return () => off?.();
  }, [controls, area, setTip]);
}

/** Handles `ui_benchmark`: pans and zooms at several levels and logs the frame times. */
export function useMcpBenchmark(controls: ViewportControls) {
  useEffect(() => {
    let off: (() => void) | null = null;
    let running = false;
    void onMcpBenchmark(async () => {
      const p = controls.project();
      if (!p || running) return;
      running = true;
      try {
        const { width, height } = controls.size();
        let [cx, cy, n] = [0, 0, 0];
        for (const b of p.blocks) {
          const at = p.layout[b.id];
          if (at) {
            cx += at.x ?? 0;
            cy += at.y ?? 0;
            n += 1;
          }
        }
        [cx, cy] = n ? [cx / n, cy / n] : [0, 0];
        const count = () => ({
          nodes: document.querySelectorAll(".react-flow__node").length,
          edges: document.querySelectorAll(".react-flow__edge").length,
        });
        for (const zoom of [1, 0.7, 0.5, 0.35, 0.25, 0.15]) {
          const at = (dx: number) => ({
            x: width / 2 - cx * zoom + dx,
            y: height / 2 - cy * zoom,
            zoom,
          });
          controls.moveTo(at(0));
          await runFrames(12, () => undefined);
          const dom = count();
          const times = await runFrames(90, (i) => controls.follow(at(-i * 14)));
          log("bench", {
            blocks: n,
            zoom,
            pan: frameStats(times),
            dom,
            overview: !!document.querySelector(".overview"),
          });
        }
        // Zooming in and out, the way the wheel does.
        const times = await runFrames(90, (i) => {
          const zoom = 1 - 0.85 * Math.abs(Math.sin((i / 90) * Math.PI));
          controls.follow({
            x: width / 2 - cx * zoom,
            y: height / 2 - cy * zoom,
            zoom,
          });
        });
        log("bench", {
          blocks: n,
          zoom: "ramp",
          pan: frameStats(times),
          dom: count(),
        });
      } finally {
        running = false;
        log("bench-done");
      }
    }).then((fn) => (off = fn));
    return () => off?.();
  }, [controls]);
}
