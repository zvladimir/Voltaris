// A block parameter: number with unit, or a formula, with its range.

import Switch from "../Switch";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import Field from "../Field";
import type { Block, FormulaDiag, Op } from "../ipc";
import { inputUnit, isOn, paramUnit } from "../params";
import { useStore } from "../store";
import { formatField, formatSI, parseQuantity } from "../units";
import { RangeRow } from "./fields";

function formulaMessage(
  t: (k: string, o?: Record<string, unknown>) => string,
  d: FormulaDiag,
): string {
  return t(`formula.${d.code}`, { detail: d.detail ?? "" });
}

/** Number or `=formula`: one field for both, like a spreadsheet cell. */
export function ParamField(
  { block, paramKey }: { block: Block; paramKey: string },
) {
  const { t } = useTranslation();
  const apply = useStore.getState().apply;
  const formula = block.formulas?.[paramKey];
  const computed = useStore((s) => s.doc?.formula_values[block.id]?.[paramKey]);
  const problem = useStore((s) =>
    s.doc?.formula_errors.find((d) =>
      d.block === block.id && d.key === paramKey
    )
  );
  const unit = inputUnit(paramKey);
  const number = block.params[paramKey] ?? 0;
  const [rangeOpen, setRangeOpen] = useState(false);
  const range = block.ranges?.[paramKey];
  const unused = (paramKey === "efficiency" && (block.curves ?? []).length > 0) ||
    (paramKey === "vf" && (block.diode_points ?? []).length > 0);
  // `efficiency` may be a formula over the operating point (Vin, Iout); it has no single value.
  const dynamicEfficiency = paramKey === "efficiency" &&
    formula !== undefined && computed === undefined;

  function commit(text: string): boolean {
    const trimmed = text.trim();
    const ops: Op[] = [];
    if (trimmed.startsWith("=")) {
      const body = trimmed.slice(1).trim();
      if (body === "") return false;
      ops.push({ SetFormula: { id: block.id, key: paramKey, formula: body } });
    } else {
      const parsed = parseQuantity(trimmed, unit);
      if (parsed === null) return false;
      if (formula !== undefined) {
        ops.push({
          SetFormula: { id: block.id, key: paramKey, formula: null },
        });
      }
      ops.push({ SetParam: { id: block.id, key: paramKey, value: parsed } });
    }
    void apply(ops.length === 1 ? ops[0] : { Batch: { ops } });
    return true;
  }

  return (
    <>
      <Field
        label={t(`param.${paramKey}`, { defaultValue: paramKey }) +
          (unused ? ` (${t("inspector.unused")})` : "")}
        unit={unit}
        help={t(`help.param.${paramKey}`, { defaultValue: "" }) || undefined}
        value={formula !== undefined ? `= ${formula}` : formatField(number, unit)}
        onCommit={commit}
        error={problem ? formulaMessage(t, problem) : null}
        hint={formula !== undefined && computed != null
          ? `= ${formatSI(computed, paramUnit(paramKey))}`
          : dynamicEfficiency
          ? t("inspector.dynamicFormula")
          : null}
        extra={
          <button
            className="mini"
            title={`${t("inspector.range")}: ${t("help.range")}`}
            aria-pressed={rangeOpen || !!range}
            onClick={(e) => {
              e.preventDefault();
              setRangeOpen(!rangeOpen);
            }}
          >
            ↔
          </button>
        }
      />
      {(rangeOpen || range) && (
        <RangeRow id={block.id} paramKey={paramKey} range={range} unit={unit} />
      )}
    </>
  );
}

/** The on / off switch of a block: a button, not a number. */
export function EnabledToggle({ block }: { block: Block }) {
  const { t } = useTranslation();
  const on = isOn(block);
  return (
    <div className="field enabled-toggle">
      <span>{t("inspector.enabled")}</span>
      <div className="sw-cell">
        <Switch
          checked={on}
          label={t("inspector.enabled")}
          title={on ? t("block.switchOff") : t("block.switchOn")}
          onChange={(next) =>
            void useStore.getState().apply({
              SetEnabled: { id: block.id, enabled: next },
            })}
        />
        <span className="sw-t" aria-hidden="true">
          {on ? t("block.on") : t("block.off")}
        </span>
      </div>
    </div>
  );
}
