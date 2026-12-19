import { type NodeProps, NodeResizer } from "@xyflow/react";
import { useTranslation } from "react-i18next";
import type { Block } from "../ipc";
import { useStore } from "../store";
import { blockValue, formatCell, systemValue, visibleBlocks } from "../tables";
import type { TableNodeT } from "./types";

const NO_BLOCKS: Block[] = [];

/** A table of results on the schematic: a row per block, a column per quantity. */
export default function TableNode({ data, selected }: NodeProps<TableNodeT>) {
  const { t } = useTranslation();
  const { table } = data;
  const blocks = useStore((s) => s.doc?.project.blocks) ?? NO_BLOCKS;
  const result = useStore((s) => s.doc?.result ?? null);
  const findings = useStore((s) => s.doc?.findings);
  const stale = useStore((s) => s.doc?.result_stale ?? false);
  const { apply } = useStore.getState();
  const rows = visibleBlocks(table, blocks.map((b) => b.id));
  const level = (id: string) =>
    findings?.some((f) => f.block === id && f.severity === "Error")
      ? "is-error"
      : findings?.some((f) => f.block === id && f.severity === "Warning")
      ? "is-warning"
      : "";
  return (
    <div className={selected ? "chart-node selected" : "chart-node"}>
      <NodeResizer
        isVisible={selected}
        minWidth={160}
        minHeight={110}
        onResizeEnd={(_, p) =>
          void apply({
            SetTable: {
              id: table.id,
              table: {
                ...table,
                width: Math.round(p.width),
                height: Math.round(p.height),
              },
              pos: { x: p.x, y: p.y },
            },
          })}
      />
      <div className="chart-title">{table.title || t("tablew.untitled")}</div>
      <div
        className={stale
          ? "table-body nodrag nowheel stale"
          : "table-body nodrag nowheel"}
      >
        {table.columns.length === 0 || (rows.length === 0 && !table.system)
          ? <p className="hint">{t("tablew.empty")}</p>
          : (
            <table>
              <thead>
                <tr>
                  <th>{t("tablew.block")}</th>
                  {table.columns.map((c) => (
                    <th key={c}>{t(`tablew.col.${c}`)}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {rows.map((id) => {
                  const b = blocks.find((x) => x.id === id);
                  return (
                    <tr key={id} className={level(id)}>
                      <td>{b?.name}</td>
                      {table.columns.map((c) => (
                        <td key={c}>
                          {formatCell(c, blockValue(c, result?.blocks[id]))}
                        </td>
                      ))}
                    </tr>
                  );
                })}
                {table.system && (
                  <tr className="total">
                    <td>{t("tablew.system")}</td>
                    {table.columns.map((c) => (
                      <td key={c}>{formatCell(c, systemValue(c, result))}</td>
                    ))}
                  </tr>
                )}
              </tbody>
            </table>
          )}
      </div>
    </div>
  );
}
