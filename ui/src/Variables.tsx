import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Variable } from "./ipc";
import { renameVariable } from "./ipc";
import Section from "./Section";
import { useStore } from "./store";
import { formatQuantity, parseQuantity } from "./units";

/** Stable empty list: a selector must not return a new array on every call. */
const NONE: Variable[] = [];

const NAME = /^[\p{L}_][\p{L}\p{N}_]*$/u;
const RESERVED = [
  "Vin",
  "Vout",
  "Iout",
  "min",
  "max",
  "abs",
  "sqrt",
  "exp",
  "ln",
  "pow",
];

function nameError(name: string, others: string[]): string | null {
  if (!NAME.test(name)) return "invalid";
  if (RESERVED.includes(name)) return "reserved";
  if (others.includes(name)) return "duplicate";
  return null;
}

function Row({ v, others }: { v: Variable; others: string[] }) {
  const { t } = useTranslation();
  const apply = useStore.getState().apply;
  const problem = useStore((s) =>
    s.doc?.formula_errors.find((d) => d.block === null && d.key === v.name)
  );
  const computed = useStore((s) => s.doc?.variable_values?.[v.name]);
  const shown = v.formula ? `= ${v.formula}` : formatQuantity(v.value);
  const [name, setName] = useState(v.name);
  const [value, setValue] = useState(shown);
  const [unit, setUnit] = useState(v.unit);
  const [bad, setBad] = useState(false);
  useEffect(() => {
    setName(v.name);
    setValue(shown);
    setUnit(v.unit);
    setBad(false);
    // `shown` follows name, value, unit and formula
  }, [v.name, v.value, v.unit, v.formula]);

  async function commit() {
    if (nameError(name, others) !== null) {
      setBad(true);
      return;
    }
    const store = useStore.getState();
    // The row can be one render behind a rename that is still in flight.
    let base = store.doc?.project.variables.find((x) => x.name === v.name) ?? v;
    if (name !== base.name) {
      if (store.doc?.project.variables.some((x) => x.name === name)) {
        setBad(true);
        return;
      }
      try {
        await renameVariable(base.name, name);
      } catch {
        setBad(true);
        return;
      }
      const renamed = useStore.getState().doc?.project.variables.find((x) =>
        x.name === name
      );
      if (!renamed) return;
      base = renamed;
    }
    const text = value.trim();
    let formula: string | null = null;
    let parsed = base.value;
    if (text === shown) {
      // Not edited: keep whatever the rename did to the formula.
      formula = base.formula ?? null;
    } else if (text.startsWith("=")) {
      formula = text.slice(1).trim();
      if (formula === "") {
        setBad(true);
        return;
      }
    } else {
      const number = parseQuantity(text, unit.trim());
      if (number === null) {
        setBad(true);
        return;
      }
      parsed = number;
    }
    setBad(false);
    if (
      parsed === base.value && unit === base.unit &&
      formula === (base.formula ?? null)
    ) return;
    void apply({
      SetVariable: {
        name,
        var: { name, value: parsed, unit: unit.trim(), formula },
      },
    });
  }

  const input = (
    val: string,
    set: (s: string) => void,
    label: string,
    cls = "",
  ) => (
    <input
      className={cls}
      value={val}
      aria-label={label}
      aria-invalid={bad}
      onChange={(e) => set(e.target.value)}
      onBlur={() => void commit()}
      onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
    />
  );
  return (
    <>
      <div className="var-row">
        {input(name, setName, t("variables.name"), "var-name")}
        <span>=</span>
        {input(value, setValue, t("variables.value"))}
        {input(unit, setUnit, t("variables.unit"), "var-unit")}
        <button
          className="mini"
          aria-label={t("variables.remove")}
          title={t("help.variables.remove")}
          onClick={() => void apply({ SetVariable: { name: v.name, var: null } })}
        >
          ×
        </button>
      </div>
      {v.formula && computed != null && (
        <small className="hint">
          = {formatQuantity(computed)} {v.unit}
        </small>
      )}
      {bad && <small className="field-error">{t("variables.badValue")}</small>}
      {problem && (
        <small className="field-error">
          {t(`formula.${problem.code}`, { detail: problem.detail ?? "" })}
        </small>
      )}
    </>
  );
}

/** Project variables: named numbers for formulas and sweeps. */
export default function Variables() {
  const { t } = useTranslation();
  const variables = useStore((s) => s.doc?.project.variables) ?? NONE;
  const apply = useStore.getState().apply;

  function add() {
    let n = variables.length + 1;
    while (variables.some((v) => v.name === `var${n}`)) n += 1;
    const name = `var${n}`;
    void apply({
      SetVariable: { name, var: { name, value: 1, unit: "", formula: null } },
    });
  }

  return (
    <Section id="variables" title={t("variables.title")}>
      <p className="hint">{t("variables.hint")}</p>
      {variables.length === 0 && <p className="hint">{t("variables.empty")}</p>}
      {variables.map((v) => (
        <Row
          key={v.name}
          v={v}
          others={variables.filter((o) => o !== v).map((o) => o.name)}
        />
      ))}
      <button title={t("help.variables.add")} onClick={add}>
        {t("variables.add")}
      </button>
    </Section>
  );
}
