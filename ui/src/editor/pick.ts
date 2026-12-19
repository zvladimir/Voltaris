// What is selected on the canvas, as one rule: the ids that are picked, and whether the old
// selection stays (`add`). Marquee, a click on a wire, "select all" and "select these blocks" all
// go through it. Only an item whose selected state changes gets a new object, so that only that
// one is drawn again.

type Selectable = { id: string; selected?: boolean };

export type Pick = {
  nodes: ReadonlySet<string> | "all";
  edges: ReadonlySet<string> | "all";
  /** Keep what is selected now besides the picked items. */
  add?: boolean;
};

function pickIn<T extends Selectable>(
  items: T[],
  picked: ReadonlySet<string> | "all",
  add: boolean,
): T[] {
  return items.map((item) => {
    const selected = picked === "all" || picked.has(item.id) || (add && !!item.selected);
    return !!item.selected === selected ? item : { ...item, selected };
  });
}

/** The nodes and the edges with the pick applied. */
export function pick<N extends Selectable, E extends Selectable>(
  nodes: N[],
  edges: E[],
  p: Pick,
): { nodes: N[]; edges: E[] } {
  const add = p.add ?? false;
  return { nodes: pickIn(nodes, p.nodes, add), edges: pickIn(edges, p.edges, add) };
}
