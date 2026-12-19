// Zoom of a chart by the pinch of a touchpad (it arrives as a wheel event with Ctrl held), and
// the guard that keeps such gestures from scaling the whole window. Plain logic, so it can be
// tested.

/** How fast the wheel zooms: a factor of 2 per 500 units of `deltaY`, as in React Flow. */
const WHEEL_SPEED = 0.002;

/**
 * The x range after one pinch step. `at` is where the pointer is in the range (0 at the left
 * edge, 1 at the right); that point stays under the pointer. A negative `deltaY` (fingers apart)
 * zooms in (see `WHEEL_SPEED`). The range stays inside `[lo, hi]` and never gets smaller than 1/10000 of it.
 */
export function zoomRange(
  min: number,
  max: number,
  at: number,
  deltaY: number,
  lo: number,
  hi: number,
): [number, number] {
  const span = max - min;
  const whole = hi - lo;
  if (!(span > 0) || !(whole > 0)) return [min, max];
  const step = Math.max(-1500, Math.min(1500, deltaY));
  const next = Math.min(
    whole,
    Math.max(whole * 1e-4, span * Math.pow(2, step * WHEEL_SPEED)),
  );
  const anchor = min + Math.max(0, Math.min(1, at)) * span;
  let a = anchor - Math.max(0, Math.min(1, at)) * next;
  let b = a + next;
  if (a < lo) {
    b += lo - a;
    a = lo;
  }
  if (b > hi) {
    a = Math.max(lo, a - (b - hi));
    b = hi;
  }
  return [a, b];
}

/**
 * Stops the browser from scaling the whole window: Ctrl and the wheel (which is also how a
 * touchpad pinch arrives), the gesture events of WebKit, and the zoom keys. The wheel event still
 * goes on to the schematic and the charts, which zoom themselves.
 */
export function installNoPageZoom(target: Window = window): () => void {
  const wheel = (e: WheelEvent) => {
    if (e.ctrlKey || e.metaKey) e.preventDefault();
  };
  const gesture = (e: Event) => e.preventDefault();
  const key = (e: KeyboardEvent) => {
    if ((e.ctrlKey || e.metaKey) && ["+", "-", "=", "_", "0"].includes(e.key)) {
      e.preventDefault();
    }
  };
  target.addEventListener("wheel", wheel, { passive: false, capture: true });
  target.addEventListener("keydown", key, { capture: true });
  for (const name of ["gesturestart", "gesturechange", "gestureend"]) {
    target.addEventListener(name, gesture, { passive: false });
  }
  return () => {
    target.removeEventListener("wheel", wheel, { capture: true });
    target.removeEventListener("keydown", key, { capture: true });
    for (const name of ["gesturestart", "gesturechange", "gestureend"]) {
      target.removeEventListener(name, gesture);
    }
  };
}

/** The `deltaY` of the wheel event that stands for a pinch that scaled by `ratio` (>1: apart). */
export function pinchDeltaY(ratio: number): number {
  return -Math.log2(ratio) / WHEEL_SPEED;
}

/**
 * A pinch that the native side caught (see `keep_page_zoom` in src-tauri): the window does not
 * get it, the page is told where the fingers are and by how much they spread, and plays it as the
 * Ctrl + wheel event a browser would make of it, at that point. The schematic and the charts
 * zoom by it as by any pinch.
 */
export function pinchToWheel(x: number, y: number, ratio: number): void {
  if (!(ratio > 0) || !Number.isFinite(ratio)) return;
  const target = document.elementFromPoint(x, y) ?? document.body;
  target.dispatchEvent(
    new WheelEvent("wheel", {
      bubbles: true,
      cancelable: true,
      ctrlKey: true,
      clientX: x,
      clientY: y,
      deltaY: pinchDeltaY(ratio),
    }),
  );
}

/** Lets the native side hand pinches to the page. */
export function installNativePinch(target: Window = window): void {
  (target as unknown as { __voltarisPinch?: typeof pinchToWheel })
    .__voltarisPinch = pinchToWheel;
}
