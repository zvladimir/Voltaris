import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import Chart from "./LazyChart";
import Field, { AreaField } from "./Field";
import { profileWaveform } from "./ipc";
import type { Block, LoadProfile, ProfileQuantity, ProfileShape } from "./ipc";
import {
  defaultShape,
  KINDS,
  kindOf,
  naturalHorizon,
  newProfile,
  sequenceToText,
  statesToText,
  tableToText,
  textToSequence,
  textToStates,
  textToTable,
  unitOf,
} from "./profiles";
import type { ShapeKind } from "./profiles";
import { useStore } from "./store";
import { formatQuantity, formatSI, parseQuantity } from "./units";

/** Stable empty lists: a store selector must not return a new array on every call. */
const NONE: LoadProfile[] = [];
const NONE_BLOCKS: Block[] = [];

function ShapeEditor({
  profile,
  update,
}: {
  profile: LoadProfile;
  update: (shape: ProfileShape) => void;
}) {
  const { t } = useTranslation();
  const unit = unitOf(profile.quantity);
  const s = profile.shape;
  const num = (
    label: string,
    value: number | null,
    u: string,
    set: (v: number) => ProfileShape,
  ) => (
    <Field
      key={label}
      label={label}
      unit={u}
      value={formatQuantity(value)}
      onCommit={(text) => {
        const v = parseQuantity(text, u);
        if (v === null) return false;
        update(set(v));
        return true;
      }}
    />
  );
  if (s.Constant) {
    return (
      <>
        {num(
          t("profile.value"),
          s.Constant.value,
          unit,
          (value) => ({ Constant: { value } }),
        )}
      </>
    );
  }
  if (s.Table) {
    const table = s.Table;
    return (
      <>
        <label className="field">
          <span title={t("help.profile.interpolation")}>
            {t("profile.interpolation")}
          </span>
          <select
            value={table.interpolation}
            onChange={(e) =>
              update({
                Table: {
                  ...table,
                  interpolation: e.target.value as "Step" | "Linear",
                },
              })}
          >
            <option value="Linear">{t("profile.linear")}</option>
            <option value="Step">{t("profile.step")}</option>
          </select>
        </label>
        <AreaField
          label=""
          rows={6}
          value={tableToText(table.points)}
          hint={t("profile.tableHint", { unit })}
          onCommit={(text) => {
            const points = textToTable(text, unit);
            if (!points) return false;
            update({ Table: { ...table, points } });
            return true;
          }}
        />
      </>
    );
  }
  if (s.Periodic) {
    const p = s.Periodic;
    return (
      <>
        {num(
          t("profile.period"),
          p.period,
          "s",
          (period) => ({ Periodic: { ...p, period } }),
        )}
        <Field
          label={t("profile.duty")}
          help={t("help.profile.duty")}
          unit="%"
          value={formatQuantity((p.duty ?? 0) * 100)}
          onCommit={(text) => {
            const v = parseQuantity(text.replace("%", ""), "");
            if (v === null) return false;
            update({ Periodic: { ...p, duty: v / 100 } });
            return true;
          }}
        />
        {num(
          t("profile.high"),
          p.high,
          unit,
          (high) => ({ Periodic: { ...p, high } }),
        )}
        {num(
          t("profile.low"),
          p.low,
          unit,
          (low) => ({ Periodic: { ...p, low } }),
        )}
        {num(
          t("profile.delay"),
          p.delay,
          "s",
          (delay) => ({ Periodic: { ...p, delay } }),
        )}
      </>
    );
  }
  const st = s.States!;
  const states = st.states.map((x) => ({ name: x.name, value: x.value ?? 0 }));
  const sequence = st.sequence.map((x) => ({
    state: x.state,
    duration: x.duration ?? 0,
  }));
  return (
    <>
      <AreaField
        label={t("profile.states")}
        help={t("help.profile.states")}
        value={statesToText(states)}
        hint={t("profile.statesHint", { unit })}
        onCommit={(text) => {
          const next = textToStates(text, unit);
          if (!next) return false;
          // Keep the sequence for states that still exist by name.
          const kept = sequence
            .map((x) => ({ name: states[x.state]?.name, duration: x.duration }))
            .map((x) => ({
              state: next.findIndex((n) => n.name === x.name),
              duration: x.duration,
            }))
            .filter((x) => x.state >= 0);
          update({
            States: {
              ...st,
              states: next,
              sequence: kept.length > 0 ? kept : [{ state: 0, duration: 1 }],
            },
          });
          return true;
        }}
      />
      <AreaField
        label={t("profile.sequence")}
        help={t("help.profile.sequence")}
        value={sequenceToText(sequence, states)}
        hint={t("profile.sequenceHint")}
        onCommit={(text) => {
          const next = textToSequence(text, states);
          if (!next) return false;
          update({ States: { ...st, sequence: next } });
          return true;
        }}
      />
      <label className="field check">
        <input
          type="checkbox"
          checked={st.repeat}
          onChange={(e) =>
            update({ States: { ...st, repeat: e.target.checked } })}
        />
        <span>{t("profile.repeat")}</span>
      </label>
    </>
  );
}

function Preview({ profile }: { profile: LoadProfile }) {
  const { t } = useTranslation();
  const [horizon, setHorizon] = useState(() => naturalHorizon(profile));
  const [points, setPoints] = useState<[number, number][] | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Start from the profile's own length when another profile is chosen.
  useEffect(() => setHorizon(naturalHorizon(profile)), [profile.id]);
  useEffect(() => {
    let current = true;
    profileWaveform(profile, horizon).then(
      (p) => current && (setPoints(p), setError(null)),
      (e) =>
        current &&
        (setPoints(null), setError(e instanceof Error ? e.message : String(e))),
    );
    return () => {
      current = false;
    };
  }, [profile, horizon]);

  return (
    <div className="profile-preview">
      <Field
        label={t("profile.horizon")}
        help={t("help.profile.horizon")}
        unit="s"
        value={formatQuantity(horizon)}
        onCommit={(text) => {
          const v = parseQuantity(text, "s");
          if (v === null || v <= 0) return false;
          setHorizon(v);
          return true;
        }}
      />
      {error && <p className="field-error">{error}</p>}
      {points && (
        <Chart
          xs={points.map((p) => p[0])}
          series={[{
            label: profile.name || t("profile.untitled"),
            unit: unitOf(profile.quantity),
            values: points.map((p) => p[1]),
          }]}
          height={170}
        />
      )}
      {points && (
        <p className="hint">
          {t("profile.peakAverage", {
            peak: formatSI(
              Math.max(...points.map((p) => p[1])),
              unitOf(profile.quantity),
            ),
          })}
        </p>
      )}
    </div>
  );
}

/** Load profiles: how power or current of a load changes in time. */
export default function ProfilesPanel() {
  const { t } = useTranslation();
  const profiles = useStore((s) => s.doc?.project.profiles) ?? NONE;
  const blocks = useStore((s) => s.doc?.project.blocks) ?? NONE_BLOCKS;
  const loads = useMemo(() => blocks.filter((b) => b.kind === "Load"), [
    blocks,
  ]);
  const { apply } = useStore.getState();
  const [picked, setPicked] = useState<string | null>(null);
  const current = profiles.find((p) => p.id === picked) ?? profiles[0] ?? null;

  const save = (p: LoadProfile) =>
    void apply({ SetProfile: { id: p.id, profile: p } });
  function add(quantity: ProfileQuantity) {
    const p = newProfile(quantity);
    p.name = `${t(`profile.quantity.${quantity}`)} ${profiles.length + 1}`;
    save(p);
    setPicked(p.id);
  }
  const usedBy = (id: string) => loads.filter((b) => b.profile === id).length;

  return (
    <section className="tab-panel profiles-panel">
      <div className="profile-list">
        <h3>{t("profile.title")}</h3>
        {profiles.length === 0 && <p className="hint">{t("profile.empty")}</p>}
        {profiles.map((p) => (
          <div
            key={p.id}
            className={p.id === current?.id
              ? "profile-row selected"
              : "profile-row"}
          >
            <button className="plain" onClick={() => setPicked(p.id)}>
              {p.name || t("profile.untitled")}
            </button>
            <span className="count">{t(`profile.quantity.${p.quantity}`)}</span>
            {usedBy(p.id) > 0 && (
              <span className="count">
                {t("profile.usedBy", { count: usedBy(p.id) })}
              </span>
            )}
            <button
              className="mini"
              aria-label={t("profile.remove")}
              title={t("help.profile.remove")}
              onClick={() =>
                void apply({ SetProfile: { id: p.id, profile: null } })}
            >
              ×
            </button>
          </div>
        ))}
        <div className="sweep-actions">
          <button
            title={t("help.profile.addPower")}
            onClick={() => add("Power")}
          >
            {t("profile.addPower")}
          </button>
          <button
            title={t("help.profile.addCurrent")}
            onClick={() => add("Current")}
          >
            {t("profile.addCurrent")}
          </button>
        </div>
      </div>
      {current
        ? (
          <>
            <div className="profile-editor">
              <Field
                key={`${current.id}.name`}
                label={t("inspector.name")}
                help={t("help.inspector.name")}
                unit=""
                value={current.name}
                onCommit={(name) => {
                  save({ ...current, name: name.trim() });
                  return true;
                }}
              />
              <label className="field">
                <span title={t("help.profile.shape")}>
                  {t("profile.shape")}
                </span>
                <select
                  value={kindOf(current.shape)}
                  onChange={(e) =>
                    save({
                      ...current,
                      shape: defaultShape(
                        e.target.value as ShapeKind,
                        current.quantity,
                      ),
                    })}
                >
                  {KINDS.map((k) => (
                    <option key={k} value={k}>
                      {t(`profile.kind.${k}`)}
                    </option>
                  ))}
                </select>
              </label>
              <ShapeEditor
                key={current.id}
                profile={current}
                update={(shape) => save({ ...current, shape })}
              />
            </div>
            <Preview profile={current} />
          </>
        )
        : <p className="hint profile-none">{t("profile.pick")}</p>}
    </section>
  );
}
