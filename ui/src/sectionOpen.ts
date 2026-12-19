// Open / closed state of collapsible sections, remembered between sessions.
import { useState } from "react";
import { readFlags, writeJson } from "./localStore";

const SECTIONS_KEY = "voltaris.sections.v1";

/** Open / closed state of a collapsible section, remembered between sessions. */
export function useSectionOpen(
  id: string,
  initial: boolean,
): [boolean, (open: boolean) => void] {
  const [open, setOpen] = useState(() => readFlags(SECTIONS_KEY)[id] ?? initial);
  return [
    open,
    (value) => {
      setOpen(value);
      writeJson(SECTIONS_KEY, { ...readFlags(SECTIONS_KEY), [id]: value });
    },
  ];
}
