import {
  BaseEdge,
  type Edge,
  type EdgeProps,
  type ReactFlowState,
  useReactFlow,
  useStore as useFlowStore,
  useStoreApi,
} from "@xyflow/react";
import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useStore } from "../store";
import { route } from "../route";
import { useSettings } from "../settings";
import {
  buildPath,
  crossingsIn,
  indexVerticals,
  junctionDots,
  ownedParts,
  type Point,
  type VerticalIndex,
} from "../wires";

/** What every wire needs to know about the others, computed once for all of them. */
export type WireGeometry = {
  /** Vertical runs of all wires, to find where a wire crosses them. */
  verticals: VerticalIndex;
  /** Per output (`block/port`): its first wire and how many leave it (a trunk with branches). */
  branches: ReadonlyMap<string, { first: string; count: number }>;
  /** Per input (`block/port`): its first wire and how many arrive (wires that merge). */
  merges: ReadonlyMap<string, { first: string; count: number }>;
  /** Junction dots by the wire that draws them: where wires really meet. */
  dots: ReadonlyMap<string, Point[]>;
  /** The corners of each wire in flow coordinates, by wire id (what hit tests walk along). */
  points: ReadonlyMap<string, Point[]>;
  /** The parts each wire draws: a run shared by one net is drawn once (see `ownedParts`). */
  owned: ReadonlyMap<string, Point[][]>;
};

export const WireGeometryContext = createContext<WireGeometry>({
  verticals: [],
  branches: new Map(),
  merges: new Map(),
  dots: new Map(),
  points: new Map(),
  owned: new Map(),
});

const netOf = (block: string, port: string | null | undefined) =>
  `${block}/${port ?? ""}`;

/** Wires that merge into one input meet at a trunk left of it; wires that branch from one output keep the trunk right of it. */
const bendOf = (e: { data?: unknown }): number | null =>
  (e.data as { bend?: number | null } | undefined)?.bend ?? null;

const isJunction = (node: { data?: unknown } | undefined) =>
  (node?.data as { block?: { kind?: string } } | undefined)?.block?.kind ===
    "Junction";

const mergesAtTarget = (leaving: number, arriving: number) =>
  leaving <= 1 && arriving > 1;

function geometryKey(st: ReactFlowState): string {
  const out: [
    string,
    number[],
    boolean,
    number | null,
    string,
    string,
    string,
  ][] = [];
  const fanOut = new Map<string, number>();
  const fanIn = new Map<string, number>();
  for (const e of st.edges) {
    const a = netOf(e.source, e.sourceHandle);
    const b = netOf(e.target, e.targetHandle);
    fanOut.set(a, (fanOut.get(a) ?? 0) + 1);
    // A junction is a dot of its own: wires into it need no second one.
    if (!isJunction(st.nodeLookup.get(e.target))) {
      fanIn.set(b, (fanIn.get(b) ?? 0) + 1);
    }
  }
  for (const e of st.edges) {
    const a = st.nodeLookup.get(e.source);
    const b = st.nodeLookup.get(e.target);
    const sh = a?.internals.handleBounds?.source?.find((h) =>
      (h.id ?? null) === (e.sourceHandle ?? null)
    );
    const th = b?.internals.handleBounds?.target?.find((h) =>
      (h.id ?? null) === (e.targetHandle ?? null)
    );
    if (!a || !b || !sh || !th) continue;
    out.push([
      netOf(e.source, e.sourceHandle),
      [
        a.internals.positionAbsolute.x + sh.x + sh.width,
        a.internals.positionAbsolute.y + sh.y + sh.height / 2,
        b.internals.positionAbsolute.x + th.x,
        b.internals.positionAbsolute.y + th.y + th.height / 2,
      ].map((n) => Math.round(n * 10) / 10),
      mergesAtTarget(
        fanOut.get(netOf(e.source, e.sourceHandle)) ?? 0,
        fanIn.get(netOf(e.target, e.targetHandle)) ?? 0,
      ),
      bendOf(e),
      e.id,
      netOf(e.source, e.sourceHandle),
      netOf(e.target, e.targetHandle),
    ]);
  }
  return JSON.stringify(out);
}

/**
 * Geometry of all wires. The routes are read from the node positions and kept as a string while
 * nodes move, so that only real changes rebuild the index.
 */
export function useWireGeometry(edges: Edge[]): WireGeometry {
  // The routes are computed from the nodes and the edges only. They used to be computed in a
  // selector, which runs on every change of the store, the pan and zoom of every frame included:
  // a pan then cost as much as the number of wires. Now it is done when the nodes or the edges
  // change (a measurement and a drag change them too), once a frame at most.
  const api = useStoreApi();
  const [key, setKey] = useState("[]");
  useEffect(() => {
    let seen: [unknown, unknown, number] | null = null;
    let frame: number | null = null;
    const check = (st: ReactFlowState) => {
      if (
        seen && seen[0] === st.nodes && seen[1] === st.edges &&
        seen[2] === st.nodeLookup.size
      ) return;
      seen = [st.nodes, st.edges, st.nodeLookup.size];
      frame ??= requestAnimationFrame(() => {
        frame = null;
        setKey(geometryKey(api.getState()));
      });
    };
    check(api.getState());
    const off = api.subscribe(check);
    return () => {
      off();
      if (frame !== null) cancelAnimationFrame(frame);
    };
  }, [api]);
  const shapes = useMemo(
    () =>
      (JSON.parse(key) as [
        string,
        number[],
        boolean,
        number | null,
        string,
        string,
        string,
      ][]).map((
        [net, [sx, sy, tx, ty], atTarget, bend, id, a, b],
      ) => ({
        id,
        a,
        b,
        net,
        points: route(sx, sy, tx, ty, atTarget, bend).points,
      })),
    [key],
  );
  const verticals = useMemo(() => indexVerticals(shapes), [shapes]);
  const dots = useMemo(() => junctionDots(shapes), [shapes]);
  const points = useMemo(
    () => new Map(shapes.map((s) => [s.id, s.points])),
    [shapes],
  );
  const owned = useMemo(() => ownedParts(shapes), [shapes]);
  const branches = useMemo(() => {
    const map = new Map<string, { first: string; count: number }>();
    for (const e of edges) {
      const net = netOf(e.source, e.sourceHandle);
      const known = map.get(net);
      if (known) known.count += 1;
      else map.set(net, { first: e.id, count: 1 });
    }
    return map;
  }, [edges]);
  const merges = useMemo(() => {
    const map = new Map<string, { first: string; count: number }>();
    for (const e of edges) {
      const net = netOf(e.target, e.targetHandle);
      const known = map.get(net);
      if (known) known.count += 1;
      else map.set(net, { first: e.id, count: 1 });
    }
    return map;
  }, [edges]);
  return useMemo(
    () => ({ verticals, branches, merges, dots, points, owned }),
    [verticals, branches, merges, dots, points, owned],
  );
}

/** Schematic wire: orthogonal runs drawn in the chosen style; branches from one output share a trunk and get a junction. */
export default function Wire({
  id,
  source,
  sourceHandleId,
  target,
  targetHandleId,
  sourceX,
  sourceY,
  targetX,
  targetY,
  markerEnd,
  selected,
  data,
}: EdgeProps) {
  const flow = useReactFlow();
  const [dragX, setDragX] = useState<number | null>(null);
  const press = useRef<{ x: number; moved: boolean } | null>(null);
  const { verticals, branches, merges, dots, owned } = useContext(
    WireGeometryContext,
  );
  const intoJunction = useFlowStore((st) =>
    isJunction(st.nodeLookup.get(target))
  );
  const style = useSettings((s) => s.schematic);
  const net = netOf(source, sourceHandleId);
  const tnet = netOf(target, targetHandleId);
  const trunk = branches.get(net);
  const merge = merges.get(tnet);
  const atTarget = !intoJunction &&
    mergesAtTarget(trunk?.count ?? 0, merge?.count ?? 0);
  const bend = dragX ?? bendOf({ data });
  const { points, trunkX } = route(
    sourceX,
    sourceY,
    targetX,
    targetY,
    atTarget,
    bend,
  );
  const opts = {
    radius: style.wire.corner === "rounded" ? style.wire.radius : 0,
    crossing: style.wire.crossing,
    hop: style.wire.hop,
  };
  // Only the parts this wire owns: a trunk shared by a net is drawn once.
  const path = (owned.get(id) ?? [points])
    .map((line) =>
      buildPath(
        line,
        opts,
        style.wire.crossing === "none"
          ? new Map()
          : crossingsIn({ net, points: line }, verticals),
      )
    )
    .join(" ");
  const r = style.junction.size / 2;
  const mine = dots.get(id) ?? [];
  const wireId = id;

  const step = style.grid.gap;
  const snapX = (x: number) => Math.round(x / step) * step;
  const hasRun = Math.abs(sourceY - targetY) > 1;
  return (
    <>
      <BaseEdge
        id={id}
        path={path}
        markerEnd={markerEnd}
        className={selected ? "wire selected" : "wire"}
      />
      {hasRun && (
        // Drag the vertical run sideways to move the wire; a click on it selects the wire.
        <line
          className="wire-drag nopan nodrag"
          x1={trunkX}
          x2={trunkX}
          y1={sourceY}
          y2={targetY}
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            e.stopPropagation();
            e.currentTarget.setPointerCapture(e.pointerId);
            press.current = { x: e.clientX, moved: false };
          }}
          onPointerMove={(e) => {
            const p = press.current;
            if (!p) return;
            if (!p.moved && Math.abs(e.clientX - p.x) < 4) return;
            p.moved = true;
            setDragX(
              snapX(
                flow.screenToFlowPosition({ x: e.clientX, y: e.clientY }).x,
              ),
            );
          }}
          onPointerUp={(e) => {
            const p = press.current;
            press.current = null;
            e.currentTarget.releasePointerCapture(e.pointerId);
            if (p?.moved && dragX !== null) {
              // Only this wire moves; the others stay where they are.
              void useStore.getState().apply({
                SetWireBend: { id: wireId, bend: dragX },
              });
            } else if (p) {
              const add = e.shiftKey || e.ctrlKey || e.metaKey;
              useStore.getState().canvas?.selectWire(wireId, add);
            }
            setDragX(null);
          }}
        />
      )}
      {style.junction.shape !== "none" && mine.map((d) =>
        style.junction.shape === "square"
          ? (
            <rect
              key={`${d.x},${d.y}`}
              className="junction"
              x={d.x - r}
              y={d.y - r}
              width={2 * r}
              height={2 * r}
            />
          )
          : (
            <circle
              key={`${d.x},${d.y}`}
              className={style.junction.shape === "ring"
                ? "junction ring"
                : "junction"}
              cx={d.x}
              cy={d.y}
              r={r}
            />
          )
      )}
    </>
  );
}
