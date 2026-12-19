import { type Node, useViewport, ViewportPortal } from "@xyflow/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { familySize } from "./groups";
import type { Project } from "./ipc";

const PAD = 16;
/** Size used for a block that has not been measured yet. */
const FALLBACK = { w: 140, h: 64 };

type Frame = { id: string; x: number; y: number; w: number; h: number };

/** The box around the blocks of each group, from the live positions of the nodes. */
function frames(project: Project, nodes: Node[]): Map<string, Frame> {
  const out = new Map<string, Frame>();
  const byId = new Map(nodes.map((n) => [n.id, n]));
  for (const b of project.blocks) {
    const n = b.group ? byId.get(b.id) : undefined;
    if (!b.group || !n) continue;
    const w = n.measured?.width ?? FALLBACK.w;
    const h = n.measured?.height ?? FALLBACK.h;
    const f = out.get(b.group);
    const x1 = n.position.x - PAD;
    const y1 = n.position.y - PAD;
    const x2 = n.position.x + w + PAD;
    const y2 = n.position.y + h + PAD;
    if (!f) {
      out.set(b.group, { id: b.group, x: x1, y: y1, w: x2 - x1, h: y2 - y1 });
    } else {
      const left = Math.min(f.x, x1);
      const top = Math.min(f.y, y1);
      out.set(b.group, {
        id: b.group,
        x: left,
        y: top,
        w: Math.max(f.x + f.w, x2) - left,
        h: Math.max(f.y + f.h, y2) - top,
      });
    }
  }
  return out;
}

/**
 * A dashed frame and a name tag around every group. The tag selects the group's blocks
 * (so that they can be moved or deleted as a whole clone); a double click renames it.
 */
export default function GroupFrames({
  project,
  nodes,
  onSelect,
  onRename,
  onMove,
  step,
}: {
  project: Project;
  nodes: Node[];
  onSelect: (groupId: string) => void;
  onRename: (groupId: string, name: string) => void;
  /// New places of the group's blocks while the tag is dragged; `done` commits them.
  onMove: (places: { id: string; pos: { x: number; y: number } }[], done: boolean) => void;
  /// Grid step the moved blocks snap to.
  step: number;
}) {
  const { t } = useTranslation();
  const { zoom } = useViewport();
  const [editing, setEditing] = useState<string | null>(null);
  if (project.groups.length === 0) return null;
  const boxes = frames(project, nodes);
  const snap = (v: number) => Math.round(v / step) * step;
  const byId = new Map(nodes.map((n) => [n.id, n]));

  /** Drags the group by its tag: the blocks follow, and the last move is committed. */
  const drag = (groupId: string, e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    const target = e.currentTarget;
    const from = { x: e.clientX, y: e.clientY };
    const blocks = project.blocks.filter((b) => b.group === groupId);
    const start = blocks.map((b) => ({
      id: b.id,
      pos: byId.get(b.id)?.position ?? { x: 0, y: 0 },
    }));
    const places = (ev: PointerEvent) =>
      start.map(({ id, pos }) => ({
        id,
        pos: {
          x: snap(pos.x + (ev.clientX - from.x) / zoom),
          y: snap(pos.y + (ev.clientY - from.y) / zoom),
        },
      }));
    const move = (ev: PointerEvent) => onMove(places(ev), false);
    const up = (ev: PointerEvent) => {
      target.releasePointerCapture(ev.pointerId);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      const moved = places(ev);
      if (moved.some((p, i) => p.pos.x !== start[i].pos.x || p.pos.y !== start[i].pos.y)) {
        onMove(moved, true);
      } else {
        // A click without a drag still selects the group (the pointerdown may swallow the click).
        onSelect(groupId);
      }
    };
    target.setPointerCapture(e.pointerId);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };
  return (
    <ViewportPortal>
      {project.groups.map((g) => {
        const f = boxes.get(g.id);
        if (!f) return null;
        const size = familySize(project, g);
        return (
          <div
            key={g.id}
            className="group-frame"
            style={{
              transform: `translate(${f.x}px, ${f.y}px)`,
              width: f.w,
              height: f.h,
            }}
          >
            <div
              className="group-tag"
              title={size > 1
                ? t("help.group.tagClone", { count: size })
                : t("help.group.tag")}
              onClick={() => onSelect(g.id)}
              onPointerDown={(e) => drag(g.id, e)}
              onDoubleClick={() => setEditing(g.id)}
            >
              {editing === g.id
                ? (
                  <input
                    autoFocus
                    defaultValue={g.name}
                    aria-label={t("group.rename")}
                    onClick={(e) => e.stopPropagation()}
                    onPointerDown={(e) => e.stopPropagation()}
                    onBlur={(e) => {
                      setEditing(null);
                      onRename(g.id, e.target.value);
                    }}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") e.currentTarget.blur();
                      if (e.key === "Escape") setEditing(null);
                      e.stopPropagation();
                    }}
                  />
                )
                : (
                  <>
                    {g.name}
                    {size > 1 && <small>×{size}</small>}
                  </>
                )}
            </div>
          </div>
        );
      })}
    </ViewportPortal>
  );
}
