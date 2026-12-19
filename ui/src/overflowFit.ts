// How many buttons of a row fit into the room it has.

/** How many of the items fit into `room`, leaving space for the "more" button when some do not. */
export function fitCount(widths: number[], room: number, more: number): number {
  const total = widths.reduce((a, b) => a + b, 0);
  if (total <= room) return widths.length;
  let used = more;
  let n = 0;
  while (n < widths.length && used + widths[n] <= room) {
    used += widths[n];
    n += 1;
  }
  return n;
}
