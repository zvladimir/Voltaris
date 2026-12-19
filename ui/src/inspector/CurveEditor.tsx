import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  addPoint,
  movePoint,
  plotFloor,
  type Pt,
  removePoint,
  setValue,
  starterCurve,
} from "../curveEdit";
import type { Block } from "../ipc";
import { useStore } from "../store";
import { formatQuantity, formatSI } from "../units";

// The plot in its own units (viewBox): left and bottom margins hold the labels.
const W = 300;
const H = 132;
const L = 36;
const R = 292;
const T = 8;
const B = 108;

/**
 * The efficiency of a converter against its output current, as a plot: drag a point, click the
 * plot to add one, right-click a point (or press Delete, or the cross in the table) to remove it.
 * A converter with curves for several input voltages shows one curve at a time.
 */
export default function CurveEditor({ block }: { block: Block }) {
  const { t } = useTranslation();
  const apply = useStore.getState().apply;
  const curves = block.curves ?? [];
  const [pick, setPick] = useState(0);
  const index = Math.min(pick, Math.max(0, curves.length - 1));
  const curve = curves[index];
  // While a point is dragged the plot follows the pointer; the model is changed once, on release.
  const [draft, setDraft] = useState<Pt[] | null>(null);
  const svg = useRef<SVGSVGElement>(null);
  const dragging = useRef<number | null>(null);

  if (!curve) {
    const imax = block.limits?.i_out_max ?? 3;
    const eta = block.params.efficiency ?? 0.9;
    return (
      <div className="ce-wrap">
        <p className="ce-hint">{t("curve.none")}</p>
        <button
          onClick={() =>
            void apply({
              SetCurves: {
                id: block.id,
                curves: [{ vin: 12, points: starterCurve(eta, imax) }],
              },
            })}
        >
          {t("curve.create")}
        </button>
      </div>
    );
  }

  const points: Pt[] = draft ?? curve.points.map((p) => ({ iout: p.iout ?? 0, eta: p.eta ?? 0 }));
  const xmax = Math.max(block.limits?.i_out_max ?? 0, points[points.length - 1].iout, 0.001);
  const ymin = plotFloor(points);
  const ymax = 100;
  const sx = (v: number) => L + (v / xmax) * (R - L);
  const sy = (v: number) => B - ((v - ymin) / (ymax - ymin)) * (B - T);
  const commit = (next: Pt[]) =>
    void apply({
      SetCurves: {
        id: block.id,
        curves: curves.map((c, i) => (i === index ? { ...c, points: next } : c)),
      },
    });
  const fromEvent = (e: { clientX: number; clientY: number }): [number, number] => {
    const r = svg.current!.getBoundingClientRect();
    const px = ((e.clientX - r.left) / r.width) * W;
    const py = ((e.clientY - r.top) / r.height) * H;
    const x = Math.min(xmax, Math.max(0, ((px - L) / (R - L)) * xmax));
    const y = Math.min(ymax, Math.max(ymin, ymin + ((B - py) / (B - T)) * (ymax - ymin)));
    return [x, y / 100];
  };
  const path = points
    .map((p, i) => `${i ? "L" : "M"}${sx(p.iout).toFixed(1)} ${sy(p.eta * 100).toFixed(1)}`)
    .join(" ");
  // Horizontal lines every 20 % (every 10 % when the plot is short), the top one at 100 %.
  const step = ymax - ymin > 30 ? 20 : 10;
  const ticks: number[] = [];
  for (let v = ymax; v >= ymin; v -= step) ticks.push(v);

  return (
    <div className="ce-wrap">
      {curves.length > 1 && (
        <div className="ce-tabs" role="tablist">
          {curves.map((c, i) => (
            <button
              key={i}
              role="tab"
              aria-selected={i === index}
              className={i === index ? "on" : ""}
              onClick={() => {
                setPick(i);
                setDraft(null);
              }}
            >
              {formatSI(c.vin, "V")}
            </button>
          ))}
        </div>
      )}
      <svg
        ref={svg}
        className="ce-svg"
        viewBox={`0 0 ${W} ${H}`}
        role="img"
        aria-label={t("curve.title")}
        onPointerDown={(e) => {
          if (e.target === svg.current || (e.target as SVGElement).dataset.bg) {
            const [x, y] = fromEvent(e);
            commit(addPoint(points, x, y, xmax));
          }
        }}
      >
        <rect data-bg="1" x={L} y={T} width={R - L} height={B - T} fill="transparent" />
        {ticks.map((v) => (
          <g key={v} pointerEvents="none">
            <line x1={L} x2={R} y1={sy(v)} y2={sy(v)} stroke="var(--border)" />
            <text x={L - 6} y={sy(v) + 4} textAnchor="end" fill="var(--muted)" fontSize="10">
              {Math.round(v)} %
            </text>
          </g>
        ))}
        {[0, 0.5, 1].map((f) => (
          <text
            key={f}
            x={sx(f * xmax)}
            y={B + 16}
            textAnchor={f === 0 ? "start" : f === 1 ? "end" : "middle"}
            fill="var(--muted)"
            fontSize="10"
            pointerEvents="none"
          >
            {formatSI(f * xmax, "A")}
          </text>
        ))}
        <path d={path} fill="none" stroke="var(--ok)" strokeWidth="2" strokeLinejoin="round" pointerEvents="none" />
        {points.map((p, i) => (
          <circle
            key={i}
            cx={sx(p.iout)}
            cy={sy(p.eta * 100)}
            r="5"
            className="ce-pt"
            tabIndex={0}
            role="slider"
            aria-label={t("curve.point", { n: i + 1, i: formatSI(p.iout, "A"), e: Math.round(p.eta * 1000) / 10 })}
            onPointerDown={(e) => {
              e.stopPropagation();
              e.currentTarget.setPointerCapture(e.pointerId);
              dragging.current = i;
              setDraft(points);
            }}
            onPointerMove={(e) => {
              if (dragging.current !== i) return;
              const [x, y] = fromEvent(e);
              setDraft(movePoint(points, i, x, y, xmax));
            }}
            onPointerUp={() => {
              if (dragging.current === i && draft) commit(draft);
              dragging.current = null;
              setDraft(null);
            }}
            onContextMenu={(e) => {
              e.preventDefault();
              e.stopPropagation();
              commit(removePoint(points, i));
            }}
            onKeyDown={(e) => {
              if (e.key === "Delete" || e.key === "Backspace") {
                e.preventDefault();
                e.stopPropagation();
                commit(removePoint(points, i));
              } else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
                e.preventDefault();
                e.stopPropagation();
                commit(movePoint(points, i, p.iout, p.eta + (e.key === "ArrowUp" ? 0.01 : -0.01), xmax));
              }
            }}
          />
        ))}
      </svg>
      <p className="ce-hint">{t("curve.hint")}</p>
      <div className="ce-tbl">
        <span className="ce-h">{t("curve.current")}</span>
        <span className="ce-h">{t("curve.efficiency")}</span>
        <span />
        {points.map((p, i) => (
          <PointRow
            key={`${i}:${p.iout}:${p.eta}`}
            p={p}
            i={i}
            canRemove={points.length > 2}
            onValue={(field, text) => {
              const next = setValue(points, i, field, text, xmax);
              if (next) commit(next);
              return next !== null;
            }}
            onRemove={() => commit(removePoint(points, i))}
          />
        ))}
      </div>
    </div>
  );
}

function PointRow({
  p,
  i,
  canRemove,
  onValue,
  onRemove,
}: {
  p: Pt;
  i: number;
  canRemove: boolean;
  onValue: (field: 0 | 1, text: string) => boolean;
  onRemove: () => void;
}) {
  const { t } = useTranslation();
  const field = (f: 0 | 1, value: string, label: string) => (
    <input
      defaultValue={value}
      aria-label={label}
      onBlur={(e) => {
        if (!onValue(f, e.target.value)) e.target.value = value;
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
      }}
    />
  );
  return (
    <>
      {field(0, formatQuantity(p.iout), t("curve.currentOf", { n: i + 1 }))}
      {field(1, String(Math.round(p.eta * 1000) / 10), t("curve.efficiencyOf", { n: i + 1 }))}
      <button
        className="ce-x"
        title={canRemove ? t("curve.remove") : t("curve.keepTwo")}
        aria-label={t("curve.removeOf", { n: i + 1 })}
        disabled={!canRemove}
        onClick={onRemove}
      >
        ×
      </button>
    </>
  );
}
