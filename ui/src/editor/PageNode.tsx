import { type NodeProps, NodeResizer } from "@xyflow/react";
import Icon from "../Icons";
import { useStore } from "../store";
import type { PageNodeT } from "./types";

/**
 * A page frame of a report: a dashed sheet under the schematic with a title tab above its corner.
 * Only the tab takes the mouse (drag it to carry everything inside the sheet along); the sheet
 * itself lets clicks through to the blocks and widgets on it.
 */
export default function PageNode({ data, selected }: NodeProps<PageNodeT>) {
  const { page } = data;
  const { apply } = useStore.getState();
  return (
    <div className={selected ? "page-node selected" : "page-node"}>
      <NodeResizer
        isVisible={selected}
        minWidth={80}
        minHeight={80}
        onResizeEnd={(_, p) =>
          void apply({
            SetPage: {
              id: page.id,
              page: {
                ...page,
                width: Math.round(p.width),
                height: Math.round(p.height),
              },
              pos: { x: p.x, y: p.y },
            },
          })}
      />
      <div className="page-head">
        <Icon name="page" />
        <span>{page.title}</span>
      </div>
    </div>
  );
}
