// Input fields of the inspector that edit more than one number.

import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Range } from "../ipc";
import { useStore } from "../store";
import { formatField, parseQuantity } from "../units";

export function CurvesField({
  label,
  hint,
  value,
  onCommit,
}: {
  label: string;
  hint: string;
  value: string;
  onCommit: (text: string) => boolean;
}) {
  const [text, setText] = useState(value);
  const [invalid, setInvalid] = useState(false);
  useEffect(() => {
    setText(value);
    setInvalid(false);
  }, [value]);

  return (
    <label className="field">
      <span>{label}</span>
      <textarea
        rows={4}
        spellCheck={false}
        value={text}
        aria-invalid={invalid}
        placeholder="12: 0.01=0.62, 0.1=0.85, 1=0.92"
        onChange={(e) => setText(e.target.value)}
        onBlur={() => {
          if (text !== value) setInvalid(!onCommit(text));
        }}
      />
      <small className="hint">{hint}</small>
    </label>
  );
}

/** Min / max of a parameter, used by scenarios. Both empty removes the range. */
export function RangeRow({
  id,
  paramKey,
  range,
  unit,
}: {
  id: string;
  paramKey: string;
  range: Range | undefined;
  unit: string;
}) {
  const { t } = useTranslation();
  const apply = useStore.getState().apply;
  const [min, setMin] = useState(range ? formatField(range.min, unit) : "");
  const [max, setMax] = useState(range ? formatField(range.max, unit) : "");
  const [invalid, setInvalid] = useState(false);
  const [rmin, rmax] = [range?.min, range?.max];
  useEffect(() => {
    setMin(rmin !== undefined ? formatField(rmin, unit) : "");
    setMax(rmax !== undefined ? formatField(rmax, unit) : "");
    setInvalid(false);
  }, [rmin, rmax, unit]);

  function commit() {
    const empty = min.trim() === "" && max.trim() === "";
    if (empty) {
      setInvalid(false);
      if (range) void apply({ SetRange: { id, key: paramKey, range: null } });
      return;
    }
    const lo = parseQuantity(min, unit);
    const hi = parseQuantity(max, unit);
    if (lo === null || hi === null || lo > hi) {
      setInvalid(true);
      return;
    }
    setInvalid(false);
    if (range?.min !== lo || range?.max !== hi) {
      void apply({
        SetRange: { id, key: paramKey, range: { min: lo, max: hi } },
      });
    }
  }

  const input = (value: string, set: (v: string) => void, label: string) => (
    <input
      value={value}
      placeholder={label}
      aria-label={label}
      aria-invalid={invalid}
      onChange={(e) => set(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
    />
  );
  return (
    <div className="range-row">
      <span>{t("inspector.range")}</span>
      {input(min, setMin, t("inspector.min"))}
      {input(max, setMax, t("inspector.max"))}
      <em>{unit}</em>
    </div>
  );
}
