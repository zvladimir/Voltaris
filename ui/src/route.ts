import { type Point, simplify } from "./wires";

/** How far right of its block a wire runs before turning; branches of one output share this trunk. */
export const TRUNK_OFFSET = 24;

/**
 * Orthogonal route of one wire; the single place that knows how wires leave and enter blocks.
 * The vertical run is right of the output; with `atTarget` (wires that merge into one input) it
 * is left of the input instead, so that the merging wires share it. A wire dragged by the user has
 * its own `bend`: the x of the vertical run, wherever that is (even beyond the input, where the
 * wire doubles back).
 */
export function route(
  sx: number,
  sy: number,
  tx: number,
  ty: number,
  atTarget = false,
  bend?: number | null,
): { points: Point[]; trunkX: number } {
  const trunkX = bend ?? (atTarget ? tx - TRUNK_OFFSET : sx + TRUNK_OFFSET);
  const points = simplify([
    { x: sx, y: sy },
    { x: trunkX, y: sy },
    { x: trunkX, y: ty },
    { x: tx, y: ty },
  ]);
  return { points, trunkX };
}
