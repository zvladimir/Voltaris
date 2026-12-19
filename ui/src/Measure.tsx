import { Profiler, type ReactNode } from "react";
import { onRender, perfEnabled } from "./perf";

/** Records render times of an area when measurements are on (see perf.ts). */
export default function Measure(
  { id, children }: { id: string; children: ReactNode },
) {
  return perfEnabled
    ? <Profiler id={id} onRender={onRender}>{children}</Profiler>
    : children;
}
