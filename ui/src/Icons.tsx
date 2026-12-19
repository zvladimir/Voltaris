import type { ReactNode } from "react";

const paths: Record<string, ReactNode> = {
  undo: (
    <>
      <path d="M5 4 2 7l3 3" />
      <path d="M2 7h7a4 4 0 0 1 0 8H5" />
    </>
  ),
  redo: (
    <>
      <path d="m11 4 3 3-3 3" />
      <path d="M14 7H7a4 4 0 0 0 0 8h4" />
    </>
  ),
  cut: (
    <>
      <circle cx="4.5" cy="12" r="2" />
      <circle cx="11.5" cy="12" r="2" />
      <path d="M5.5 10.2 11 2M10.5 10.2 5 2" />
    </>
  ),
  copy: (
    <>
      <rect x="5.5" y="5.5" width="8" height="8" rx="1.2" />
      <path d="M10.5 5.5v-3a1 1 0 0 0-1-1h-6a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2" />
    </>
  ),
  paste: (
    <>
      <rect x="3" y="3" width="10" height="11" rx="1.2" />
      <path d="M6 3V2h4v1M6 7h4M6 10h4" />
    </>
  ),
  trash: (
    <>
      <path d="M2.5 4.5h11M6 4.5V2.5h4v2M4 4.5l.7 9h6.6l.7-9" />
      <path d="M6.5 7v4M9.5 7v4" />
    </>
  ),
  search: (
    <>
      <circle cx="7" cy="7" r="4.5" />
      <path d="m10.5 10.5 3.5 3.5" />
    </>
  ),
  export: (
    <>
      <path d="M8 10V2M5 5l3-3 3 3" />
      <path d="M3 9v5h10V9" />
    </>
  ),
  auto: (
    <>
      <path d="M13 8a5 5 0 0 1-8.7 3.4M3 8a5 5 0 0 1 8.7-3.4" />
      <path d="M12.6 2v3h-3M3.4 14v-3h3" />
    </>
  ),
  page: (
    <>
      <path d="M3 2.5h10v11H3z" strokeDasharray="2 1.6" />
      <path d="M5.5 6h5M5.5 8.5h5M5.5 11h3" />
    </>
  ),
  panelLeft: (
    <>
      <rect x="2" y="3" width="12" height="10" rx="1.2" />
      <path d="M6 3v10" />
    </>
  ),
  panelRight: (
    <>
      <rect x="2" y="3" width="12" height="10" rx="1.2" />
      <path d="M10 3v10" />
    </>
  ),
  chart: (
    <>
      <path d="M2 2v12h12" />
      <path d="m4.5 10 3-3.5 2.5 2 3.5-4.5" />
    </>
  ),
  table: (
    <>
      <rect x="2" y="3" width="12" height="10" rx="1.2" />
      <path d="M2 6.5h12M2 9.8h12M6.5 3v10" />
    </>
  ),
  text: (
    <>
      <path d="M3 4V3h10v1M8 3v10M6 13h4" />
    </>
  ),
  gear: (
    <>
      <circle cx="8" cy="8" r="2.2" />
      <path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M12.6 3.4l-1.4 1.4M4.8 11.2l-1.4 1.4" />
    </>
  ),
  group: (
    <>
      <rect
        x="1.5"
        y="1.5"
        width="13"
        height="13"
        rx="1.5"
        strokeDasharray="2 2"
      />
      <rect x="4" y="5" width="3.5" height="3.5" rx="0.6" />
      <rect x="9" y="8" width="3.5" height="3.5" rx="0.6" />
    </>
  ),
  clone: (
    <>
      <rect
        x="1.5"
        y="1.5"
        width="8.5"
        height="8.5"
        rx="1.2"
        strokeDasharray="2 2"
      />
      <rect
        x="6"
        y="6"
        width="8.5"
        height="8.5"
        rx="1.2"
        strokeDasharray="2 2"
      />
      <path d="M10.2 10.2h.1" />
    </>
  ),
  ungroup: (
    <>
      <rect x="1.5" y="1.5" width="5" height="5" rx="1" />
      <rect x="9.5" y="9.5" width="5" height="5" rx="1" />
      <path d="M9 4.2h3.3v3.3M4.2 9v3.3h3.3" />
    </>
  ),
  chevron: <path d="m6 4 4 4-4 4" />,
  warning: (
    <>
      <path d="M8 2 1.5 13.5h13z" />
      <path d="M8 6.5v3.5M8 11.8v.4" />
    </>
  ),
  error: (
    <>
      <circle cx="8" cy="8" r="6" />
      <path d="m5.8 5.8 4.4 4.4M10.2 5.8 5.8 10.2" />
    </>
  ),
  doc: (
    <>
      <path d="M3.5 1.5h6l3 3v10h-9z" />
      <path d="M9.5 1.5v3h3" />
    </>
  ),
  newFile: (
    <>
      <path d="M3.5 1.5h6l3 3v10h-9z" />
      <path d="M9.5 1.5v3h3M8 7.5v4M6 9.5h4" />
    </>
  ),
  open: <path d="M1.5 3.5h4l1.5 1.5h7v8h-12.5z" />,
  save: (
    <>
      <path d="M2.5 2.5h9l2 2v9h-11z" />
      <path d="M5 2.5v3.5h5V2.5M5 13.5v-4h6v4" />
    </>
  ),
  saveAs: (
    <>
      <path d="M2.5 2.5h7M2.5 2.5v11h11V9" />
      <path d="M5 13.5v-4h4" />
      <path d="M12 1.5v5M9.5 4h5" />
    </>
  ),
  play: <path d="M4.5 2.5v11l9-5.5z" />,
  align: (
    <>
      <rect x="2" y="2" width="12" height="12" rx="1.2" />
      <path d="M2 6h12M2 10h12M6 2v12M10 2v12" />
    </>
  ),
  profiles: <path d="M2 12h3V5h3v5h3V3h3" />,
  timeline: (
    <>
      <circle cx="8" cy="8" r="6" />
      <path d="M8 4.5V8l2.5 1.5" />
    </>
  ),
  transient: <path d="M1.5 8c1.5-5 3-5 4 0s2.5 5 4 0 2-5 5 0" />,
  scenarios: (
    <>
      <path d="M8 2 2 5l6 3 6-3z" />
      <path d="m2 8 6 3 6-3M2 11l6 3 6-3" />
    </>
  ),
  sweeps: (
    <>
      <path d="M2 4h12M2 8h12M2 12h12" />
      <circle cx="5" cy="4" r="1.5" />
      <circle cx="10.5" cy="8" r="1.5" />
      <circle cx="7" cy="12" r="1.5" />
    </>
  ),
  spice: (
    <>
      <rect x="4" y="4" width="8" height="8" rx="1" />
      <path d="M6.5 1.5v2.5M9.5 1.5v2.5M6.5 12v2.5M9.5 12v2.5M1.5 6.5h2.5M1.5 9.5h2.5M12 6.5h2.5M12 9.5h2.5" />
    </>
  ),
  link: (
    <>
      <path d="M6.5 9.5a3 3 0 0 0 4.2 0l2-2a3 3 0 0 0-4.2-4.2l-1 1" />
      <path d="M9.5 6.5a3 3 0 0 0-4.2 0l-2 2a3 3 0 0 0 4.2 4.2l1-1" />
    </>
  ),
  dots: (
    <>
      <circle cx="3.5" cy="8" r="0.9" />
      <circle cx="8" cy="8" r="0.9" />
      <circle cx="12.5" cy="8" r="0.9" />
    </>
  ),
  bolt: <path d="M9 1.5 3.5 9H8l-1 5.5L12.5 7H8z" />,
  heart: <path d="M8 13.5S2 9.8 2 5.9A3.1 3.1 0 0 1 8 4.6a3.1 3.1 0 0 1 6 1.3c0 3.9-6 7.6-6 7.6z" />,
  help: (
    <>
      <circle cx="8" cy="8" r="6" />
      <path d="M6.1 6.2a1.9 1.9 0 1 1 2.9 1.7c-.6.4-1 .8-1 1.6" />
      <path d="M8 11.6v.4" />
    </>
  ),
  bug: (
    <>
      <rect x="5" y="5" width="6" height="8" rx="3" />
      <path d="M6.5 5a1.5 1.5 0 0 1 3 0M2 7.5h3M11 7.5h3M2.5 12 5 10.5M13.5 12 11 10.5M2.5 3.5 5 5.5M13.5 3.5 11 5.5M5 9h6" />
    </>
  ),
};

/** 16 px line icons; the parent button supplies the label (aria-label / title). */
export default function Icon({ name }: { name: keyof typeof paths }) {
  return (
    <svg
      className="icon"
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {paths[name]}
    </svg>
  );
}
