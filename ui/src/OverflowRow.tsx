import {
  Children,
  isValidElement,
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import Icon from "./Icons";
import { fitCount } from "./overflowFit";

const isSeparator = (n: ReactNode) =>
  isValidElement<{ className?: string }>(n) && n.props.className === "vsep";

/**
 * A row of buttons that never grows past its room: what does not fit is left out of the row and
 * shown in a menu behind a ">" button. The separators (`span.vsep`) mark groups and are dropped
 * at the edges of what is shown.
 */
export default function OverflowRow({ children }: { children: ReactNode }) {
  const { t } = useTranslation();
  const items = Children.toArray(children);
  const box = useRef<HTMLDivElement>(null);
  const ruler = useRef<HTMLDivElement>(null);
  const [count, setCount] = useState(items.length);
  const [open, setOpen] = useState(false);
  const menu = useRef<HTMLDivElement>(null);

  const measure = useCallback(() => {
    const room = box.current?.clientWidth ?? 0;
    const widths = Array.from(ruler.current?.children ?? []).map((c) =>
      (c as HTMLElement).getBoundingClientRect().width
    );
    if (widths.length === 0 || room === 0) return;
    const gap = parseFloat(getComputedStyle(ruler.current!).columnGap) || 0;
    setCount(fitCount(widths.map((w) => w + gap), room, 40));
  }, []);

  useLayoutEffect(measure);
  useEffect(() => {
    const watch = new ResizeObserver(measure);
    if (box.current) watch.observe(box.current);
    if (ruler.current) watch.observe(ruler.current);
    return () => watch.disconnect();
  }, [measure]);

  // The menu stays inside the window: it is moved back by what would stick out on either side.
  useLayoutEffect(() => {
    const el = menu.current;
    if (!open || !el) return;
    el.style.transform = "";
    const r = el.getBoundingClientRect();
    const right = r.right - (window.innerWidth - 8);
    const left = 8 - r.left;
    if (right > 0) el.style.transform = `translateX(${-right}px)`;
    else if (left > 0) el.style.transform = `translateX(${left}px)`;
  }, [open, count]);

  // The menu closes on a click elsewhere and on Escape.
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false);
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", key);
    };
  }, [open]);

  let shown = items.slice(0, count);
  while (shown.length > 0 && isSeparator(shown[shown.length - 1])) shown = shown.slice(0, -1);
  const rest = items.slice(count).filter((n) => !isSeparator(n));
  const hasMore = rest.length > 0;

  return (
    <div className="overflow-row" ref={box}>
      <div className="overflow-shown">{shown}</div>
      {hasMore && (
        <div className="overflow-more">
          <button
            className="icon-button"
            aria-haspopup="menu"
            aria-expanded={open}
            title={t("topbar.more")}
            aria-label={t("topbar.more")}
            onClick={() => setOpen(!open)}
          >
            <Icon name="chevron" />
          </button>
          {open && (
            <div className="overflow-menu" role="menu" ref={menu} onClick={() => setOpen(false)}>
              {rest}
            </div>
          )}
        </div>
      )}
      <div className="overflow-ruler" ref={ruler} aria-hidden="true" inert>
        {items}
      </div>
    </div>
  );
}
