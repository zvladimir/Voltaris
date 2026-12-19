import type { ReactNode } from "react";
import Icon from "./Icons";
import { useSectionOpen } from "./sectionOpen";

/** A collapsible group of fields; its state is remembered. */
export default function Section({
  id,
  title,
  defaultOpen = true,
  badge,
  help,
  children,
}: {
  id: string;
  title: string;
  defaultOpen?: boolean;
  badge?: ReactNode;
  /** Tooltip over the heading. */
  help?: string;
  children: ReactNode;
}) {
  const [open, setOpen] = useSectionOpen(id, defaultOpen);
  return (
    <section className="section">
      <button
        className="section-head"
        aria-expanded={open}
        title={help}
        onClick={() => setOpen(!open)}
      >
        <span className={open ? "chev open" : "chev"}>
          <Icon name="chevron" />
        </span>
        {title}
        {badge}
      </button>
      {open && <div className="section-body">{children}</div>}
    </section>
  );
}
