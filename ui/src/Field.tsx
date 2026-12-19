import { type ReactNode, useEffect, useState } from "react";

/** A labelled text input that commits on blur / Enter and follows the model when it changes. */
export default function Field({
  label,
  unit,
  value,
  onCommit,
  hint,
  error,
  placeholder,
  extra,
  help,
}: {
  label: string;
  unit: string;
  value: string;
  /** Returns false when the text is not acceptable. */
  onCommit: (text: string) => boolean;
  /** Small line under the input (for example the value of a formula). */
  hint?: ReactNode;
  /** Message from the core about this field (for example a formula problem). */
  error?: string | null;
  placeholder?: string;
  /** Extra control next to the unit. */
  extra?: ReactNode;
  /** Explanation shown as a tooltip over the whole field. */
  help?: string;
}) {
  const [text, setText] = useState(value);
  const [invalid, setInvalid] = useState(false);
  useEffect(() => {
    setText(value);
    setInvalid(false);
  }, [value]);

  function commit() {
    if (text === value) return;
    setInvalid(!onCommit(text));
  }

  return (
    <label className="field" title={help}>
      <span>{label}</span>
      <div className="input-row">
        <input
          value={text}
          title={text}
          placeholder={placeholder}
          aria-invalid={invalid || !!error}
          onChange={(e) => setText(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter") e.currentTarget.blur();
            if (e.key === "Escape") {
              setText(value);
              setInvalid(false);
            }
          }}
        />
        <em>{unit}</em>
        {extra}
      </div>
      {error
        ? <small className="field-error">{error}</small>
        : hint
        ? <small className="hint">{hint}</small>
        : null}
    </label>
  );
}

/** A labelled multi-line text field (tables, curves); commits on blur. */
export function AreaField({
  label,
  hint,
  value,
  rows = 4,
  placeholder,
  onCommit,
  help,
}: {
  label: string;
  hint?: string;
  value: string;
  rows?: number;
  placeholder?: string;
  onCommit: (text: string) => boolean;
  help?: string;
}) {
  const [text, setText] = useState(value);
  const [invalid, setInvalid] = useState(false);
  useEffect(() => {
    setText(value);
    setInvalid(false);
  }, [value]);
  return (
    <label className="field" title={help}>
      {label !== "" && <span>{label}</span>}
      <textarea
        rows={rows}
        spellCheck={false}
        value={text}
        placeholder={placeholder}
        aria-invalid={invalid}
        onChange={(e) => setText(e.target.value)}
        onBlur={() => {
          if (text !== value) setInvalid(!onCommit(text));
        }}
      />
      {hint && <small className="hint">{hint}</small>}
    </label>
  );
}
