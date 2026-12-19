import type { Block, Variable } from "./ipc";
import { useStore } from "./store";
import type { Context } from "./textvars";

const NO_BLOCKS: Block[] = [];
const NO_VARIABLES: Variable[] = [];
const NO_FORMULAS: Record<string, Record<string, number | null>> = {};
const NO_VARIABLE_VALUES: Record<string, number | null> = {};

/** What `{references}` in a text can point to: variables, block parameters, results. */
export function useTextContext(): Context {
  const variables = useStore((s) => s.doc?.project.variables) ?? NO_VARIABLES;
  const blocks = useStore((s) => s.doc?.project.blocks) ?? NO_BLOCKS;
  const formulaValues = useStore((s) => s.doc?.formula_values) ?? NO_FORMULAS;
  const variableValues = useStore((s) => s.doc?.variable_values) ??
    NO_VARIABLE_VALUES;
  const result = useStore((s) => s.doc?.result ?? null);
  return { variables, blocks, formulaValues, variableValues, result };
}
