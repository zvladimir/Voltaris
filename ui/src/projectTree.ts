// The project as a tree that follows the wires of the schematic: a block holds what is fed from
// its output. Plain logic, without React, so that it can be tested.

import type { BlockKind, Project } from "./ipc";

export type TreeKind = "source" | "converter" | "load" | "passive";

export type TreeNode = {
  id: string;
  name: string;
  kind: TreeKind;
  /** What is fed from this block. */
  children: TreeNode[];
  /**
   * The block was already listed under another block that feeds it too (merged wires): this is
   * only a link to it, not a second copy.
   */
  link: boolean;
};

export function treeKind(kind: BlockKind): TreeKind {
  return kind === "Source"
    ? "source"
    : kind === "Converter"
    ? "converter"
    : kind === "Load"
    ? "load"
    : "passive";
}

/**
 * The roots are the blocks nothing feeds (sources, or blocks not wired yet). Children and roots
 * are ordered by position on the schematic (top to bottom, then left to right), so the tree reads
 * like the picture. A block fed by two blocks stays under the first one met; under the other it
 * is a link. A loop of wires cannot trap the walk: every block is listed in full once.
 */
export function buildTree(
  project: Pick<Project, "blocks" | "wires" | "layout">,
): TreeNode[] {
  const blocks = new Map(project.blocks.map((b) => [b.id, b]));
  const pos = (id: string) => {
    const at = project.layout[id];
    return { x: at?.x ?? 0, y: at?.y ?? 0 };
  };
  const order = (a: string, b: string) =>
    pos(a).y - pos(b).y || pos(a).x - pos(b).x ||
    (blocks.get(a)!.name < blocks.get(b)!.name ? -1 : 1);

  const out = new Map<string, string[]>();
  const fed = new Set<string>();
  for (const w of project.wires) {
    const from = w.from.block, to = w.to.block;
    if (from === to || !blocks.has(from) || !blocks.has(to)) continue;
    const list = out.get(from) ?? [];
    if (!list.includes(to)) list.push(to);
    out.set(from, list);
    fed.add(to);
  }

  const listed = new Set<string>();
  const node = (id: string, link: boolean): TreeNode => {
    const b = blocks.get(id)!;
    const result: TreeNode = {
      id,
      name: b.name,
      kind: treeKind(b.kind),
      children: [],
      link,
    };
    if (link) return result;
    listed.add(id);
    result.children = (out.get(id) ?? []).sort(order).map((c) =>
      node(c, listed.has(c))
    );
    return result;
  };

  const roots = project.blocks.map((b) => b.id).filter((id) => !fed.has(id))
    .sort(order);
  const tree = roots.map((id) => node(id, false));
  // blocks that only feed each other in a loop have no root: start from the first of them
  for (const id of project.blocks.map((b) => b.id).sort(order)) {
    if (!listed.has(id)) tree.push(node(id, false));
  }
  return tree;
}

/**
 * The tree reduced to the blocks whose name has `query` in it and the blocks above them (so the
 * way to a hit stays visible). An empty query keeps everything.
 */
export function filterTree(tree: TreeNode[], query: string): TreeNode[] {
  const q = query.trim().toLowerCase();
  if (q === "") return tree;
  const walk = (n: TreeNode): TreeNode | null => {
    const kids = n.children.flatMap((c) => walk(c) ?? []);
    return n.name.toLowerCase().includes(q) || kids.length > 0
      ? { ...n, children: kids }
      : null;
  };
  return tree.flatMap((n) => walk(n) ?? []);
}

/** How many blocks of the tree are listed (links are not counted). */
export function countBlocks(tree: TreeNode[]): number {
  return tree.reduce(
    (sum, n) => sum + (n.link ? 0 : 1) + countBlocks(n.children),
    0,
  );
}
