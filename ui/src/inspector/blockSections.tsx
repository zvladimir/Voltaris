// Sections of the block inspector: limits, SPICE model, profile, component.

import { useState } from "react";
import { useTranslation } from "react-i18next";
import Field, { AreaField } from "../Field";
import Section from "../Section";
import type { Block, LoadProfile, Op } from "../ipc";
import { customToText, textToCustom } from "../customText";
import { COMPONENT_CATEGORIES, limitsOf, limitUnit } from "../params";
import { diodeToText, textToDiode } from "../diode";
import { useStore } from "../store";
import { formatQuantity, formatSI, parseQuantity } from "../units";

/** Stable empty list: a store selector must not return a new array on every call. */
const NO_PROFILES: LoadProfile[] = [];

/** A limit: a number with unit, or `=formula` over variables and block parameters. */
function LimitField({ block, limit }: { block: Block; limit: string }) {
  const { t } = useTranslation();
  const apply = useStore.getState().apply;
  const formula = block.limit_formulas?.[limit];
  const computed = useStore((s) => s.doc?.formula_values[block.id]?.[limit]);
  const problem = useStore((s) =>
    s.doc?.formula_errors.find((d) => d.block === block.id && d.key === limit)
  );
  const unit = limitUnit(limit);
  const value = block.limits?.[limit] ?? null;
  const shown = formula !== undefined
    ? `= ${formula}`
    : value !== null
    ? formatQuantity(value)
    : "";

  function commit(text: string): boolean {
    const trimmed = text.trim();
    const ops: Op[] = [];
    if (trimmed.startsWith("=")) {
      const body = trimmed.slice(1).trim();
      if (body === "") return false;
      ops.push({ SetLimitFormula: { id: block.id, key: limit, formula: body } });
    } else {
      const parsed = trimmed === "" ? null : parseQuantity(trimmed, unit);
      if (trimmed !== "" && parsed === null) return false;
      // A number owns the key: the core drops an old formula (and undo restores it).
      if (parsed !== value || formula !== undefined) {
        ops.push({ SetLimit: { id: block.id, key: limit, value: parsed } });
      }
    }
    if (ops.length === 0) return true;
    void apply(ops.length === 1 ? ops[0] : { Batch: { ops } });
    return true;
  }

  return (
    <Field
      label={t(`limit.${limit}`)}
      help={t(`help.limit.${limit}`)}
      unit={unit}
      placeholder={t("inspector.noLimit")}
      value={shown}
      onCommit={commit}
      error={problem
        ? t(`formula.${problem.code}`, { detail: problem.detail ?? "" })
        : null}
      hint={formula !== undefined && computed != null
        ? `= ${formatSI(computed, unit)}`
        : null}
    />
  );
}

export function Limits({ block }: { block: Block }) {
  const { t } = useTranslation();
  const keys = limitsOf(block.kind);
  const set = keys.filter((k) =>
    block.limits?.[k] != null || block.limit_formulas?.[k] !== undefined
  ).length;
  return (
    <Section
      id="limits"
      title={t("inspector.limits")}
      help={t("help.inspector.limits")}
      defaultOpen={false}
      badge={set > 0 ? <span className="count">{set}</span> : null}
    >
      <p className="hint">{t("inspector.limitsHint")}</p>
      {keys.map((key) => (
        <LimitField key={`${block.id}.${key}`} block={block} limit={key} />
      ))}
    </Section>
  );
}

/** The pins of a connector: one field that changes the port pairs on the schematic too. */
export function ConnectorPins({ block }: { block: Block }) {
  const { t } = useTranslation();
  const apply = useStore.getState().apply;
  // Matches MAX_CONNECTOR_PINS in the model.
  const MAX = 64;
  const pins = block.ports.filter((p) => p.direction === "In").length;
  return (
    <Field
      label={t("param.pins")}
      unit=""
      help={t("help.param.pins")}
      hint={t("inspector.pinsHint")}
      value={String(pins)}
      onCommit={(text) => {
        const n = Number(text.trim().replace(",", "."));
        if (!Number.isInteger(n) || n < 1 || n > MAX) return false;
        void apply({ SetPins: { id: block.id, pins: n } });
        return true;
      }}
    />
  );
}

/** The forward points of a diode, from its datasheet. */
export function DiodeSection({ block }: { block: Block }) {
  const { t } = useTranslation();
  const { apply } = useStore.getState();
  const points = block.diode_points ?? [];
  return (
    <Section
      id="diode"
      title={t("inspector.diode")}
      help={t("help.inspector.diode")}
      defaultOpen={points.length > 0}
    >
      <AreaField
        key={`${block.id}.diode`}
        label=""
        rows={6}
        value={diodeToText(points)}
        hint={t("inspector.diodeHint")}
        placeholder={t("inspector.diodePlaceholder")}
        onCommit={(text) => {
          const parsed = textToDiode(text);
          if (parsed === null) return false;
          void apply({
            SetDiodePoints: { id: block.id, points: parsed },
          });
          return true;
        }}
      />
    </Section>
  );
}

/** The behaviour of a custom block: parameters, formulas for the port currents, data tables. */
export function CustomSection({ block }: { block: Block }) {
  const { t } = useTranslation();
  const { apply } = useStore.getState();
  return (
    <Section id="custom" title={t("custom.title")} defaultOpen>
      <p className="hint">{t("custom.help")}</p>
      <AreaField
        key={`${block.id}.custom`}
        label=""
        rows={12}
        value={customToText(block.custom, block.params)}
        hint={t("custom.syntax")}
        onCommit={(text) => {
          const parsed = textToCustom(text);
          if ("line" in parsed) return false;
          void apply({
            SetCustom: {
              id: block.id,
              custom: parsed.model,
              params: parsed.params,
            },
          });
          return true;
        }}
      />
    </Section>
  );
}


/** Which load profile drives this load over time (see the Profiles panel). */
export function ProfileSelect({ block }: { block: Block }) {
  const { t } = useTranslation();
  const profiles = useStore((s) => s.doc?.project.profiles) ?? NO_PROFILES;
  const { apply } = useStore.getState();
  return (
    <Section
      id="profile"
      title={t("profile.title")}
      defaultOpen={block.profile !== null}
    >
      <label className="field">
        <span>{t("profile.assigned")}</span>
        <select
          value={block.profile ?? ""}
          onChange={(e) =>
            void apply({
              SetBlockProfile: {
                id: block.id,
                profile: e.target.value === "" ? null : e.target.value,
              },
            })}
        >
          <option value="">{t("profile.none")}</option>
          {profiles.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name || t("profile.untitled")}{" "}
              ({t(`profile.quantity.${p.quantity}`)})
            </option>
          ))}
        </select>
      </label>
      {profiles.length === 0 && (
        <p className="hint">{t("profile.createFirst")}</p>
      )}
    </Section>
  );
}

export function ComponentInfo({ block }: { block: Block }) {
  const { t, i18n } = useTranslation();
  const library = useStore((s) => s.library);
  const [saving, setSaving] = useState(false);
  const [name, setName] = useState(block.name);
  const [category, setCategory] = useState("Custom");
  const ref = block.component;
  const entry = ref
    ? library.find((e) =>
      e.component.id === ref.id && e.component.version === ref.version
    )
    : undefined;
  const title = entry
    ? (entry.component.name[i18n.language] ?? entry.component.name.en)
    : ref?.id;

  return (
    <Section
      id="component"
      title={t("inspector.component")}
      defaultOpen={false}
    >
      {ref && (
        <p className="hint">
          <b>{title}</b> · v{ref.version}
        </p>
      )}
      {entry?.component.note && (
        <p className="hint">
          {entry.component.note[i18n.language] ?? entry.component.note.en}
        </p>
      )}
      {saving
        ? (
          <div className="save-component">
            <input
              value={name}
              aria-label={t("inspector.componentName")}
              onChange={(e) => setName(e.target.value)}
            />
            <select
              value={category}
              onChange={(e) => setCategory(e.target.value)}
            >
              {["Custom", ...COMPONENT_CATEGORIES].map((c) => (
                <option key={c} value={c}>
                  {t(`library.category.${c}`, { defaultValue: c })}
                </option>
              ))}
            </select>
            <button
              disabled={name.trim() === ""}
              onClick={() => {
                void useStore.getState().saveComponent(
                  block.id,
                  name.trim(),
                  category,
                );
                setSaving(false);
              }}
            >
              {t("inspector.save")}
            </button>
            <button onClick={() => setSaving(false)}>
              {t("inspector.cancel")}
            </button>
          </div>
        )
        : (
          <button onClick={() => setSaving(true)}>
            {t("inspector.saveComponent")}
          </button>
        )}
    </Section>
  );
}
