import { type NodeProps, NodeResizer } from "@xyflow/react";
import { useTranslation } from "react-i18next";
import Chart from "../LazyChart";
import { resolveSeries } from "../charts";
import type { ChartWidget } from "../ipc";
import { useStore } from "../store";
import type { ChartNodeT } from "./types";

/** A chart widget on the schematic: drag it by the title, resize it by the handles when selected. */
export default function ChartNode({ data, selected }: NodeProps<ChartNodeT>) {
  const { t } = useTranslation();
  const { chart, timeline } = data;
  const blocks = useStore((s) => s.doc?.project.blocks);
  const { apply } = useStore.getState();
  const label = (ref: ChartWidget["series"][number]) => {
    const q = t(`timeline.q.${ref.quantity}`);
    const name = ref.block === null
      ? null
      : blocks?.find((b) => b.id === ref.block)?.name;
    return name ? `${name} · ${q}` : q;
  };
  const curves = timeline ? resolveSeries(chart, timeline, label) : [];
  return (
    <div className={selected ? "chart-node selected" : "chart-node"}>
      <NodeResizer
        isVisible={selected}
        minWidth={160}
        minHeight={110}
        onResizeEnd={(_, p) =>
          void apply({
            SetChart: {
              id: chart.id,
              chart: {
                ...chart,
                width: Math.round(p.width),
                height: Math.round(p.height),
              },
              pos: { x: p.x, y: p.y },
            },
          })}
      />
      <div className="chart-title">{chart.title || t("chartw.untitled")}</div>
      <div className="chart-body nodrag">
        {timeline && curves.length > 0
          ? <Chart xs={timeline.times} series={curves} fill />
          : (
            <p className="hint">
              {chart.series.length === 0
                ? t("chartw.noSeries")
                : timeline
                ? t("chartw.noData")
                : t(`chartw.run.${chart.source}`)}
            </p>
          )}
      </div>
    </div>
  );
}
