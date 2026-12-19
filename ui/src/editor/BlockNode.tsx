import {
  Handle,
  type NodeProps,
  Position,
  useStore as useFlowStore,
} from "@xyflow/react";
import { useTranslation } from "react-i18next";
import { isOn } from "../params";
import { useSettings } from "../settings";
import { resultBadge } from "../results";
import { useStore } from "../store";
import { blockHeight, connectorHeight } from "./blockSize";
import type { BlockNode } from "./types";

export default function BlockNodeView({ data }: NodeProps<BlockNode>) {
  const { t, i18n } = useTranslation();
  const library = useStore((s) => s.library);
  const formulaCount = useStore((s) => s.doc?.formula_values[data.block.id]?.count);
  const { block, result, severity, shorted } = data;
  // The count is a parameter (it may be a formula): show it when it is more than one.
  const count = Math.max(1, formulaCount ?? block.params.count ?? 1);
  // A count is always whole; never show a fraction even if a broken formula makes one.
  const countText = Number.isInteger(count) ? count : null;
  // Below this zoom the small print is unreadable anyway: keep the name and the main number.
  const exporting = useStore((s) => s.exporting);
  const compact = useFlowStore((st) => st.transform[2] < 0.6) && !exporting;
  // Far out the text is a blur: it is not drawn (the box keeps its size, so wires stay put).
  const far = useFlowStore((st) => st.transform[2] < 0.3) && !exporting;
  const on = isOn(block);
  // Switched on, but no source reaches it (a block before it is off): left out of the calculation.
  const unpowered = on && result?.off === true;
  const junction = useSettings((s) => s.schematic.junction);
  const gap = useSettings((s) => s.schematic.grid.gap);
  if (block.kind === "Junction") {
    // A point where wires meet, drawn like the dots at branches of a wire.
    const r = junction.size / 2;
    return (
      <div className="junction-node" title={t("block.Junction")}>
        <Handle type="target" position={Position.Left} id="in" />
        <svg viewBox="-10 -10 20 20" aria-hidden="true">
          {junction.shape === "square"
            ? <rect className="junction" x={-r} y={-r} width={2 * r} height={2 * r} />
            : (
              <circle
                className={junction.shape === "ring" ? "junction ring" : "junction"}
                r={r}
              />
            )}
        </svg>
        <Handle type="source" position={Position.Right} id="out" />
      </div>
    );
  }
  const ref = block.component;
  const entry = ref &&
    library.find((l) =>
      l.component.id === ref.id && l.component.version === ref.version
    );
  const subtitle = entry
    ? (entry.component.name[i18n.language] ?? entry.component.name.en)
    : t(`block.${block.kind}`);
  // Several pins share one side: spread them along it instead of stacking them on one point.
  const ins = block.ports.filter((p) => p.direction === "In");
  const outs = block.ports.filter((p) => p.direction === "Out");
  const height = block.kind === "Connector"
    ? connectorHeight(ins.length, gap)
    : blockHeight(gap);
  // Ports sit on grid lines of the block, not at fractions of it.
  const top = (i: number, n: number) => {
    const free = height - (n - 1) * gap;
    const start = Math.max(gap, Math.floor(free / 2 / gap) * gap);
    return `${start + i * gap}px`;
  };
  return (
    <div
      style={block.kind === "Connector" ? { height } : undefined}
      className={[
        "block",
        `kind-${block.kind}`,
        // Own state classes: a bare `error` would also match the global `.error` utility,
        // which changes the layout (inline-flex, max-width, gap) and so the size of the block.
        severity ? `is-${severity}` : "",
        data.stale ? "stale" : "",
        compact ? "compact" : "",
        far ? "far" : "",
        on && !unpowered ? "" : "off",
      ].filter(Boolean).join(" ")}
    >
      {ins.map((p, i) => (
        <Handle
          key={p.name}
          type="target"
          position={Position.Left}
          id={p.name}
          style={{ top: top(i, ins.length) }}
        />
      ))}
      <button
        className="power nodrag nopan"
        aria-pressed={on}
        title={on ? t("block.switchOff") : t("block.switchOn")}
        onClick={(e) => {
          e.stopPropagation();
          void useStore.getState().apply({
            SetEnabled: { id: block.id, enabled: !on },
          });
        }}
      >
        ⏻
      </button>
      <strong>{block.name}</strong>
      <small className="sub">
        {countText !== null && countText > 1 && (
          <span className="mult" title={t("block.count", { count: countText })}>
            ×{countText}
          </span>
        )}
        <span className="sub-name">{subtitle}</span>
      </small>
      {!on && <small className="badge main">{t("block.off")}</small>}
      {unpowered && <small className="badge main">{t("block.noPower")}</small>}
      {shorted && (
        <small className="badge main short" title={t("scenario.shortHint")}>
          {t("block.short")}
        </small>
      )}
      {on && !unpowered && result &&
        resultBadge(result).map((line, i) => (
          <small key={i} className={i === 0 ? "badge main" : "badge"}>
            {line}
          </small>
        ))}
      {outs.map((p, i) => (
        <Handle
          key={p.name}
          type="source"
          position={Position.Right}
          id={p.name}
          style={{ top: top(i, outs.length) }}
        />
      ))}
    </div>
  );
}
