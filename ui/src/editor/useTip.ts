import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import type { TipAt } from "./BlockTip";

/**
 * The card over a block: it comes after the pointer has rested on the block, and it stays while
 * the pointer travels onto it. `busy` is set while the user drags, pans or wires: no card then.
 */
export function useTip(area: RefObject<HTMLElement | null>) {
  const [tip, setTip] = useState<TipAt | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const busy = useRef(false);
  const hideTip = useCallback(() => {
    clearTimeout(timer.current);
    setTip(null);
  }, []);
  /** The pointer is on the card: it stays. */
  const holdTip = useCallback(() => clearTimeout(timer.current), []);
  const hideTipLater = useCallback(() => {
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setTip(null), 250);
  }, []);
  const showTip = useCallback((e: React.MouseEvent, id: string) => {
    clearTimeout(timer.current);
    if (busy.current) return;
    const el = e.currentTarget as HTMLElement;
    timer.current = setTimeout(() => {
      const field = area.current;
      if (!field || !el.isConnected) return;
      const r = el.getBoundingClientRect();
      const f = field.getBoundingClientRect();
      setTip({
        id,
        x: r.left - f.left,
        y: r.top - f.top,
        w: r.width,
        h: r.height,
        fw: f.width,
        fh: f.height,
      });
    }, 450);
  }, [area]);
  useEffect(() => () => clearTimeout(timer.current), []);
  return { tip, setTip, busy, hideTip, hideTipLater, holdTip, showTip };
}
