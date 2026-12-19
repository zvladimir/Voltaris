import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { problems } from "../problems";
import { isOn } from "../params";
import { resultRows } from "../results";
import { useStore } from "../store";
import Switch from "../Switch";

/** Where the card goes: around the block, in canvas-area pixels. */
export type TipAt = {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
  fw: number;
  fh: number;
};

const WIDTH = 232;
/** Space between the card and the block. */
const GAP = 6;

/**
 * The card over a block (after a short rest of the pointer): what the block is, its numbers, what
 * feeds it, what the analysis says about it, and a switch to turn it on or off.
 */
export default function BlockTip({
  at,
  onEnter,
  onLeave,
}: {
  at: TipAt;
  onEnter: () => void;
  onLeave: () => void;
}) {
  const { t, i18n } = useTranslation();
  const block = useStore((s) => s.doc?.project.blocks.find((b) => b.id === at.id));
  const project = useStore((s) => s.doc?.project);
  const result = useStore((s) => s.doc?.result);
  const findings = useStore((s) => s.doc?.findings);
  const formulaErrors = useStore((s) => s.doc?.formula_errors);
  const library = useStore((s) => s.library);
  // The card can be dragged away from the block; the offset starts over for another block
  // (the card is anchored to one block at a time).
  const card = useRef<HTMLDivElement>(null);
  const dragFrom = useRef<
    { x: number; y: number; dx: number; dy: number } | null
  >(null);
  const [offset, setOffset] = useState({ dx: 0, dy: 0 });
  const [dragging, setDragging] = useState(false);
  // The real height decides whether the card fits above the block: measured after each render
  // (it costs one more render when the content changes its size).
  const [height, setHeight] = useState(200);
  useLayoutEffect(() => {
    const h = card.current?.offsetHeight;
    if (h && Math.abs(h - height) > 0.5) setHeight(h);
  });
  useEffect(() => {
    dragFrom.current = null;
    setDragging(false);
    setOffset({ dx: 0, dy: 0 });
  }, [at.id]);
  if (!block || !project) return null;
  const on = isOn(block);
  const own = result?.blocks[block.id];
  const ref = block.component;
  const entry = ref &&
    library.find((l) =>
      l.component.id === ref.id && l.component.version === ref.version
    );
  const subtitle = entry
    ? (entry.component.name[i18n.language] ?? entry.component.name.en)
    : null;
  const role = t(`block.${block.kind}`);
  const unpowered = on && own?.off === true;
  const wire = project.wires.find((w) => w.to.block === block.id);
  const up = wire && project.blocks.find((b) => b.id === wire.from.block);
  const notes = problems(t, {
    diagnostics: result?.diagnostics,
    findings,
    formulaErrors,
  }).filter((r) => r.block === block.id);
  const keys = block.kind === "Load"
    ? ["v_in", "i_in", "p_in"]
    : block.kind === "Source"
    ? ["v_out", "i_out", "p_out"]
    : ["v_in", "v_out", "p_in", "p_out", "p_loss", "eta"];
  const rows = own ? resultRows(own).filter((r) => keys.includes(r.key)) : [];
  // Kept inside the canvas area, so that a dragged card cannot be lost off its edge.
  const between = (v: number, lo: number, hi: number) =>
    Math.max(lo, Math.min(v, Math.max(lo, hi)));
  // Above the block when it fits there, below it otherwise: the card never covers the ports on
  // the sides. It is centred on the block.
  const baseLeft = between(at.x + at.w / 2 - WIDTH / 2, 0, at.fw - WIDTH);
  const above = at.y - GAP - height;
  const baseTop = above >= 0 ? above : at.y + at.h + GAP;
  const left = between(baseLeft + offset.dx, 0, at.fw - WIDTH);
  const top = between(baseTop + offset.dy, 0, at.fh - height);
  const startDrag = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    dragFrom.current = {
      x: e.clientX,
      y: e.clientY,
      dx: offset.dx,
      dy: offset.dy,
    };
    setDragging(true);
  };
  const moveDrag = (e: React.PointerEvent<HTMLDivElement>) => {
    const from = dragFrom.current;
    if (!from) return;
    setOffset({
      dx: from.dx + e.clientX - from.x,
      dy: from.dy + e.clientY - from.y,
    });
  };
  const endDrag = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragFrom.current) return;
    dragFrom.current = null;
    setDragging(false);
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
  };
  return (
    <div
      ref={card}
      className="tip"
      role="group"
      aria-label={block.name}
      style={{ left, top, width: WIDTH }}
      onPointerDown={(e) => e.stopPropagation()}
      onMouseEnter={onEnter}
      // While dragged it is held, even if the pointer leaves the card on the way.
      onMouseLeave={() => {
        if (!dragging) onLeave();
      }}
    >
      <div
        className={`tip-h${dragging ? " dragging" : ""}`}
        onPointerDown={startDrag}
        onPointerMove={moveDrag}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
      >
        <b>{block.name}</b>
        <span className="tip-k">{on ? role : `${t("block.off")} · ${role}`}</span>
      </div>
      {subtitle && <div className="tip-s">{subtitle}</div>}
      {own && !unpowered
        ? (
          <div className="tip-b">
            {rows.map((r) => (
              <div className="tip-r" key={r.key}>
                <span>{t(`result.${r.key}`)}</span>
                <b>{r.value}</b>
              </div>
            ))}
          </div>
        )
        : (
          <div className="tip-s">
            {unpowered ? t("tip.noPower") : on ? t("tip.notCalculated") : t("tip.disabled")}
          </div>
        )}
      {up && <div className="tip-s">{t("tip.fedFrom", { name: up.name })}</div>}
      {notes.map((n) => (
        <div key={n.key} className={`tip-f is-${n.severity}`}>{n.text}</div>
      ))}
      <div className="tip-row">
        <span>{t("inspector.enabled")}</span>
        <div className="sw-cell">
          <Switch
            checked={on}
            label={t("inspector.enabled")}
            title={on ? t("block.switchOff") : t("block.switchOn")}
            onChange={(next) =>
              void useStore.getState().apply({
                SetEnabled: { id: block.id, enabled: next },
              })}
          />
          <span className="sw-t" aria-hidden="true">
            {on ? t("block.on") : t("block.off")}
          </span>
        </div>
      </div>
    </div>
  );
}
