// Pure editing helpers for copy / cut / paste / delete of selected blocks and wires.
// They only build ops; the core applies them (so undo and redo work as for any edit).
import type { Block, Op, Pos, Project } from "./ipc";

type Wire = Project["wires"][number];

/** Copied blocks with their positions and the wires between them. */
export type Clip = {
  blocks: Block[];
  positions: Record<string, Pos>;
  wires: Wire[];
};

/** Distance between a paste and the original, in canvas units. */
export const PASTE_STEP = 30;

/**
 * Copies the blocks with `ids`. Wires are kept only when both ends are among them: a wire to
 * a block that is not copied would have nothing to connect to.
 */
export function copyBlocks(project: Project, ids: string[]): Clip | null {
  const wanted = new Set(ids);
  const blocks = project.blocks.filter((b) => wanted.has(b.id));
  if (blocks.length === 0) return null;
  const positions: Record<string, Pos> = {};
  for (const b of blocks) {
    const p = project.layout[b.id];
    positions[b.id] = { x: p?.x ?? 0, y: p?.y ?? 0 };
  }
  return {
    blocks: structuredClone(blocks),
    positions,
    wires: structuredClone(
      project.wires.filter((w) =>
        wanted.has(w.from.block) && wanted.has(w.to.block)
      ),
    ),
  };
}

/**
 * "Buck 1" -> "Buck 2": block names are used in formulas, so a pasted block must not
 * share a name with another one. A name that is free is kept.
 */
export function uniqueName(name: string, taken: Set<string>): string {
  if (!taken.has(name)) return name;
  const base = name.replace(/\s*\d+$/, "").trim() || name;
  for (let n = 2;; n += 1) {
    const candidate = `${base} ${n}`;
    if (!taken.has(candidate)) return candidate;
  }
}

/**
 * One op that adds a copy of the clip, `offset` away from the originals, with new ids.
 * Returns the ids of the new blocks too, so they can be selected.
 */
export function buildPaste(
  project: Project,
  clip: Clip,
  offset: Pos,
  newId: () => string = () => crypto.randomUUID(),
): { op: Op; ids: string[] } {
  const taken = new Set(project.blocks.map((b) => b.name));
  const idMap = new Map<string, string>();
  const ops: Op[] = [];
  for (const original of clip.blocks) {
    const block: Block = structuredClone(original);
    block.id = newId();
    // A copy is a new block of its own, not another member of the group it was copied from.
    block.group = null;
    block.twin = null;
    block.name = uniqueName(original.name, taken);
    taken.add(block.name);
    idMap.set(original.id, block.id);
    const at = clip.positions[original.id] ?? { x: 0, y: 0 };
    ops.push({
      AddBlock: {
        block,
        pos: {
          x: (at.x ?? 0) + (offset.x ?? 0),
          y: (at.y ?? 0) + (offset.y ?? 0),
        },
      },
    });
  }
  for (const w of clip.wires) {
    const from = idMap.get(w.from.block);
    const to = idMap.get(w.to.block);
    if (from === undefined || to === undefined) continue;
    ops.push({
      Connect: {
        wire: {
          id: newId(),
          from: { block: from, port: w.from.port },
          to: { block: to, port: w.to.port },
        },
      },
    });
  }
  return { op: { Batch: { ops } }, ids: [...idMap.values()] };
}

/**
 * One op that deletes the selected blocks and wires. Wires of a removed block go with it
 * (the core cascades), so they are not disconnected a second time.
 */
export function deleteOp(
  project: Project,
  blockIds: string[],
  wireIds: string[],
): Op | null {
  const removed = new Set(
    blockIds.filter((id) => project.blocks.some((b) => b.id === id)),
  );
  const ops: Op[] = [...removed].map((id) => ({ RemoveBlock: { id } }));
  // Chart widgets share the canvas selection with blocks.
  for (const id of new Set(blockIds)) {
    if (project.charts.some((c) => c.id === id)) {
      ops.push({ SetChart: { id, chart: null, pos: null } });
    }
    if (project.tables.some((t) => t.id === id)) {
      ops.push({ SetTable: { id, table: null, pos: null } });
    }
    if (project.texts.some((t) => t.id === id)) {
      ops.push({ SetText: { id, text: null, pos: null } });
    }
    if (project.pages.some((g) => g.id === id)) {
      ops.push({ SetPage: { id, page: null, pos: null } });
    }
  }
  for (const id of new Set(wireIds)) {
    const w = project.wires.find((x) => x.id === id);
    if (w && !removed.has(w.from.block) && !removed.has(w.to.block)) {
      ops.push({ Disconnect: { id } });
    }
  }
  return ops.length === 0 ? null : { Batch: { ops } };
}
