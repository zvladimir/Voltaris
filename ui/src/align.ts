import { useSettings } from "./settings";
import { useStore } from "./store";

/** Moves the selected blocks (all of them when nothing is selected) onto the grid. */
export async function alignToGrid() {
  const st = useStore.getState();
  const project = st.doc?.project;
  if (!project) return;
  const step = useSettings.getState().schematic.grid.gap;
  const chosen = st.selection.nodes.length > 0
    ? new Set(st.selection.nodes)
    : null;
  const ops = project.blocks
    .filter((b) => !chosen || chosen.has(b.id))
    .flatMap((b) => {
      const at = project.layout[b.id];
      if (at?.x == null || at.y == null) return [];
      const pos = {
        x: Math.round(at.x / step) * step,
        y: Math.round(at.y / step) * step,
      };
      return pos.x === at.x && pos.y === at.y
        ? []
        : [{ MoveBlock: { id: b.id, pos } }];
    });
  if (ops.length > 0) {
    await st.apply(ops.length === 1 ? ops[0] : { Batch: { ops } });
  }
}
