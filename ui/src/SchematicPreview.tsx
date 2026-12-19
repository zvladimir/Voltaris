import { route } from "./route";
import { type SchematicStyle, styleClasses, styleVars } from "./schematicStyle";
import { buildPath, crossingsOf, type WireShape } from "./wires";

const W = 128;
const H = 44;
const BLOCKS = [
  { name: "Battery", sub: "Source", kind: "Source", x: 10, y: 8, out: "a" },
  {
    name: "Boost",
    sub: "Converter",
    kind: "Converter",
    x: 200,
    y: 8,
    out: "c",
  },
  { name: "Bus", sub: "Cable", kind: "Cable", x: 200, y: 108 },
  { name: "Motor", sub: "Load", kind: "Load", x: 420, y: 78 },
  { name: "MCU", sub: "Load", kind: "Load", x: 420, y: 130 },
];
const NETS = [
  { net: "a", from: [0, 30], to: [3, 100] },
  { net: "a", from: [0, 30], to: [2, 130] },
  { net: "c", from: [1, 30], to: [4, 152] },
] as const;

/** A fixed little schematic drawn with the same classes and functions as the real one. */
export default function SchematicPreview({ style }: { style: SchematicStyle }) {
  const wires = NETS.map((n, i) => {
    const a = BLOCKS[n.from[0]];
    const b = BLOCKS[n.to[0]];
    const { points, trunkX } = route(a.x + W, n.from[1], b.x, n.to[1]);
    return { i, net: n.net, points, trunkX, y: n.from[1] };
  });
  const shapes: WireShape[] = wires.map((w) => ({
    net: w.net,
    points: w.points,
  }));
  const r = style.junction.size / 2;
  return (
    <div
      className={`sch-preview ${styleClasses(style)}`}
      style={styleVars(style)}
      aria-hidden="true"
    >
      <svg width="560" height="180">
        {style.grid.show && style.grid.pattern !== "none" && (
          <>
            <defs>
              <pattern
                id="sch-grid"
                width={style.grid.gap}
                height={style.grid.gap}
                patternUnits="userSpaceOnUse"
              >
                {style.grid.pattern === "dots" && (
                  <circle
                    cx="0"
                    cy="0"
                    r={style.grid.size}
                    fill="var(--grid, var(--border))"
                  />
                )}
                {style.grid.pattern === "lines" && (
                  <path
                    d={`M0 0H${style.grid.gap}M0 0V${style.grid.gap}`}
                    stroke="var(--grid, var(--border))"
                    strokeWidth={style.grid.size}
                  />
                )}
                {style.grid.pattern === "cross" && (
                  <path
                    d={`M-${style.grid.size * 2} 0H${style.grid.size * 2}M0 -${
                      style.grid.size * 2
                    }V${style.grid.size * 2}`}
                    stroke="var(--grid, var(--border))"
                    strokeWidth={style.grid.size}
                  />
                )}
              </pattern>
            </defs>
            <rect width="560" height="180" fill="url(#sch-grid)" />
          </>
        )}
        {wires.map((w) => (
          <path
            key={w.i}
            className="wire"
            d={buildPath(
              w.points,
              {
                radius: style.wire.corner === "rounded" ? style.wire.radius : 0,
                crossing: style.wire.crossing,
                hop: style.wire.hop,
              },
              crossingsOf(
                shapes[w.i],
                shapes.filter((_, k) => k !== w.i),
              ),
            )}
          />
        ))}
        {style.junction.shape !== "none" && (
          style.junction.shape === "square"
            ? (
              <rect
                className="junction"
                x={wires[0].trunkX - r}
                y={wires[0].y - r}
                width={2 * r}
                height={2 * r}
              />
            )
            : (
              <circle
                className={style.junction.shape === "ring"
                  ? "junction ring"
                  : "junction"}
                cx={wires[0].trunkX}
                cy={wires[0].y}
                r={r}
              />
            )
        )}
      </svg>
      {BLOCKS.map((b) => (
        <div
          key={b.name}
          className={`block kind-${b.kind}`}
          style={{ left: b.x, top: b.y, width: W, height: H }}
        >
          <strong>{b.name}</strong>
          <small>{b.sub}</small>
          {b.kind !== "Source" && b.name !== "Battery" && (
            <span className="react-flow__handle react-flow__handle-left" />
          )}
          {(b.kind === "Source" || b.kind === "Converter") && (
            <span className="react-flow__handle react-flow__handle-right" />
          )}
        </div>
      ))}
    </div>
  );
}
