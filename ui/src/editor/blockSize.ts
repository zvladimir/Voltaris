/** Height of a block's name, type and two result lines, in pixels. */
export const BLOCK_CONTENT = 76;

/** Height of an ordinary block: whole grid cells, at least the content. */
export function blockHeight(gap: number): number {
  const step = gap > 0 ? gap : 20;
  return Math.ceil(BLOCK_CONTENT / step) * step;
}

/**
 * Height of a connector with `pins` pins: one grid cell between neighbouring ports and one
 * above and below them, rounded up to whole cells so the block stays on the grid. Never below
 * an ordinary block.
 */
export function connectorHeight(pins: number, gap: number): number {
  const step = gap > 0 ? gap : 20;
  const wanted = Math.max(blockHeight(step), (Math.max(1, pins) + 1) * step);
  return Math.ceil(wanted / step) * step;
}
