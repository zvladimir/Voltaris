// Nodes of the schematic canvas: blocks and the widgets placed among them.

import type { Node } from "@xyflow/react";
import type {
  Block,
  BlockResult,
  ChartWidget,
  PageWidget,
  TableWidget,
  TextWidget,
  Timeline,
} from "../ipc";

export type Severity = "error" | "warning";

export type BlockNode = Node<
  {
    block: Block;
    result?: BlockResult;
    severity?: Severity;
    stale?: boolean;
    /** The active scenario shorts this block. */
    shorted?: boolean;
  },
  "block"
>;
export type ChartNodeT = Node<
  { chart: ChartWidget; timeline: Timeline | null },
  "chart"
>;
export type TableNodeT = Node<{ table: TableWidget }, "table">;
export type TextNodeT = Node<{ text: TextWidget }, "text">;
export type PageNodeT = Node<{ page: PageWidget }, "page">;
export type AnyNode = BlockNode | ChartNodeT | TableNodeT | TextNodeT | PageNodeT;
