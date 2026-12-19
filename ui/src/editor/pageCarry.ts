// What a page frame carries along when it is dragged: every node whose middle is on the sheet.

export type Box = { id: string; type?: string; x: number; y: number; w: number; h: number };

/** Ids of the nodes (not pages) whose centre lies strictly inside the page. */
export function insidePage(page: Box, nodes: Box[]): string[] {
  return nodes
    .filter((n) => n.type !== "page" && n.id !== page.id)
    .filter((n) => {
      const [cx, cy] = [n.x + n.w / 2, n.y + n.h / 2];
      return cx > page.x && cx < page.x + page.w && cy > page.y && cy < page.y + page.h;
    })
    .map((n) => n.id);
}

/** A page being dragged and what it carries: where the page and each item were when the drag began. */
export type Carry = {
  from: { x: number; y: number };
  items: { id: string; at: { x: number; y: number } }[];
};

/** Where every carried item goes when the page is now at `page`: the same shift as the page's. */
export function carriedPositions(
  carry: Carry,
  page: { x: number; y: number },
): { id: string; pos: { x: number; y: number } }[] {
  const [dx, dy] = [page.x - carry.from.x, page.y - carry.from.y];
  return carry.items.map((i) => ({ id: i.id, pos: { x: i.at.x + dx, y: i.at.y + dy } }));
}
