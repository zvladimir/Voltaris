import { useRef } from "react";

/**
 * Draggable divider between two panels. `onResize` gets the new size computed from the drag
 * (`start` is the size when the drag began, `delta` the pointer movement along the axis).
 * Arrow keys resize in steps for keyboard users; double click resets.
 */
export default function Splitter({
  orientation,
  label,
  getSize,
  onResize,
  onReset,
  invert = false,
}: {
  /** `vertical`: a bar between left and right panels; `horizontal`: between top and bottom. */
  orientation: "vertical" | "horizontal";
  label: string;
  getSize: () => number;
  onResize: (size: number) => void;
  onReset?: () => void;
  /** The panel grows when dragged towards the start (right / bottom panels). */
  invert?: boolean;
}) {
  const drag = useRef<{ from: number; size: number } | null>(null);
  const axis = orientation === "vertical" ? "clientX" : "clientY";
  const sign = invert ? -1 : 1;

  return (
    <div
      role="separator"
      aria-orientation={orientation}
      aria-label={label}
      tabIndex={0}
      className={`splitter ${orientation}`}
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        drag.current = { from: e[axis], size: getSize() };
      }}
      onPointerMove={(e) => {
        if (!drag.current) return;
        onResize(drag.current.size + sign * (e[axis] - drag.current.from));
      }}
      onPointerUp={() => (drag.current = null)}
      onPointerCancel={() => (drag.current = null)}
      onDoubleClick={onReset}
      onKeyDown={(e) => {
        const grow = orientation === "vertical" ? "ArrowRight" : "ArrowDown";
        const shrink = orientation === "vertical" ? "ArrowLeft" : "ArrowUp";
        if (e.key !== grow && e.key !== shrink) return;
        e.preventDefault();
        const step = (e.shiftKey ? 40 : 10) * (e.key === grow ? 1 : -1);
        onResize(getSize() + sign * step);
      }}
    />
  );
}
