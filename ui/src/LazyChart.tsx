import { type ComponentProps, lazy, Suspense } from "react";

const Chart = lazy(() => import("./Chart"));

/** The chart, with uPlot loaded only once a chart is on screen (it is not needed to start). */
export default function LazyChart(props: ComponentProps<typeof Chart>) {
  return (
    <Suspense fallback={null}>
      <Chart {...props} />
    </Suspense>
  );
}
