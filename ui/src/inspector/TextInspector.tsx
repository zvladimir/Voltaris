// Inspector of a text field: the text with formatting buttons, size.

import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import Field from "../Field";
import Section from "../Section";
import type { TextWidget } from "../ipc";
import { prefixLines, wrapSelection } from "../markdown";
import { useStore } from "../store";
import { useTextContext } from "../textContext";
import { referenceNames } from "../textvars";

/** Properties of a text field: formatting buttons, a picker for values, the text and its size. */
export function TextInspector({ text }: { text: TextWidget }) {
  const { t } = useTranslation();
  const ctx = useTextContext();
  const names = referenceNames(ctx);
  const { apply } = useStore.getState();
  const area = useRef<HTMLTextAreaElement>(null);
  const [draft, setDraft] = useState(text.text);
  useEffect(() => setDraft(text.text), [text.text]);

  const save = (next: TextWidget) =>
    void apply({ SetText: { id: text.id, text: next, pos: null } });
  const commit = (value: string) => {
    if (value !== text.text) save({ ...text, text: value });
  };
  /** Applies an edit to the selection of the text area, saves it and keeps the selection. */
  function edit(
    fn: (
      v: string,
      start: number,
      end: number,
    ) => { value: string; start: number; end: number },
  ) {
    const el = area.current;
    if (!el) return;
    const r = fn(el.value, el.selectionStart, el.selectionEnd);
    setDraft(r.value);
    commit(r.value);
    requestAnimationFrame(() => {
      el.focus();
      el.setSelectionRange(r.start, r.end);
    });
  }
  const insert = (ref: string) =>
    edit((v, s, e) => {
      const piece = `{${ref}}`;
      return {
        value: v.slice(0, s) + piece + v.slice(e),
        start: s + piece.length,
        end: s + piece.length,
      };
    });

  const button = (
    label: string,
    title: string,
    fn: Parameters<typeof edit>[0],
  ) => (
    <button
      title={title}
      aria-label={title}
      onMouseDown={(e) => e.preventDefault()}
      onClick={() => edit(fn)}
    >
      {label}
    </button>
  );

  return (
    <>
      <Section id="text-main" title={t("textw.text")}>
        <div className="format-bar">
          {button("B", t("textw.bold"), (v, s, e) =>
            wrapSelection(v, s, e, "**"))}
          {button("I", t("textw.italic"), (v, s, e) =>
            wrapSelection(v, s, e, "*"))}
          {button("</>", t("textw.code"), (v, s, e) =>
            wrapSelection(v, s, e, "`"))}
          {button("H1", t("textw.h1"), (v, s, e) =>
            prefixLines(v, s, e, "# "))}
          {button("H2", t("textw.h2"), (v, s, e) =>
            prefixLines(v, s, e, "## "))}
          {button("•", t("textw.list"), (v, s, e) =>
            prefixLines(v, s, e, "- "))}
          <select
            value=""
            aria-label={t("textw.insert")}
            onChange={(e) =>
              e.target.value !== "" && insert(e.target.value)}
          >
            <option value="">{t("textw.insert")}</option>
            {names.variables.length > 0 && (
              <optgroup label={t("textw.variables")}>
                {names.variables.map((n) => (
                  <option key={n} value={n}>{n}</option>
                ))}
              </optgroup>
            )}
            <optgroup label={t("textw.results")}>
              {names.results.map((n) => <option key={n} value={n}>{n}</option>)}
            </optgroup>
            <optgroup label={t("textw.parameters")}>
              {names.parameters.map((n) => (
                <option key={n} value={n}>{n}</option>
              ))}
            </optgroup>
          </select>
        </div>
        <textarea
          ref={area}
          className="text-source"
          rows={12}
          spellCheck={false}
          value={draft}
          onChange={(e) =>
            setDraft(e.target.value)}
          onBlur={(e) =>
            commit(e.target.value)}
        />
        <p className="hint">{t("textw.hint")}</p>
      </Section>
      <Section id="text-look" title={t("textw.format")}>
        <Field
          label={t("textw.fontSize")}
          unit="px"
          value={String(text.font_size ?? 14)}
          onCommit={(v) => {
            const n = Number(v);
            if (!Number.isFinite(n) || n < 8 || n > 72) {
              return false;
            }
            save({ ...text, font_size: n });
            return true;
          }}
        />
      </Section>
      <Section id="text-actions" title={t("chartw.actions")}>
        <button
          onClick={() =>
            void apply({ SetText: { id: text.id, text: null, pos: null } })}
        >
          {t("textw.remove")}
        </button>
      </Section>
    </>
  );
}
