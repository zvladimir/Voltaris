// What a scenario is made of, as pure functions that build the ops. The panel only draws the
// tables and calls these; the core applies the ops.
import type { Block, Op, Pick, Project, Scenario, ScenarioPick } from "./ipc";

/** What the picker offers for one ranged parameter: the nominal value, or one end of its range. */
export type Choice = "Nom" | Pick;

/** Every block parameter that has a range, as the rows a scenario can pick from. */
export function rangedParams(project: Project): { block: Block; key: string }[] {
  return project.blocks.flatMap((block) =>
    Object.keys(block.ranges ?? {})
      .sort()
      .map((key) => ({ block, key }))
  );
}

/** The names of the corner scenarios, in the language of the interface. */
export type CornerNames = {
  lowInput: string;
  highInput: string;
  maxLoad: string;
  worst: string;
};

/**
 * Corner scenarios made from the ranges of the project: low input, high input, maximum load and
 * the worst case (low input with maximum load). A corner with nothing to pick is left out.
 */
export function standardScenarios(
  project: Project,
  names: CornerNames,
  newId: () => string = () => crypto.randomUUID(),
): Scenario[] {
  const ranged = rangedParams(project);
  const pick = (kind: Block["kind"], which: Pick): ScenarioPick[] =>
    ranged
      .filter((r) => r.block.kind === kind)
      .map((r) => ({ block: r.block.id, key: r.key, pick: which }));
  const defs: [string, ScenarioPick[]][] = [
    [names.lowInput, pick("Source", "Min")],
    [names.highInput, pick("Source", "Max")],
    [names.maxLoad, pick("Load", "Max")],
    [names.worst, [...pick("Source", "Min"), ...pick("Load", "Max")]],
  ];
  return defs
    .filter(([, picks]) => picks.length > 0)
    .map(([name, picks]) => ({
      id: newId(),
      name,
      picks,
      profiles: [],
      switches: [],
    }));
}

const set = (scenario: Scenario, changes: Partial<Scenario>): Op => ({
  SetScenario: { id: scenario.id, scenario: { ...scenario, ...changes } },
});

/** The scenario takes `choice` for a parameter ("Nom" drops the pick). */
export function setPick(
  scenario: Scenario,
  block: string,
  key: string,
  choice: Choice,
): Op {
  const others = scenario.picks.filter((p) => !(p.block === block && p.key === key));
  return set(scenario, {
    picks: choice === "Nom" ? others : [...others, { block, key, pick: choice }],
  });
}

/** What a load follows: "inherit" its own profile, "none", or the id of a profile. */
export function setProfileRule(scenario: Scenario, block: string, value: string): Op {
  const others = scenario.profiles.filter((p) => p.block !== block);
  return set(scenario, {
    profiles: value === "inherit"
      ? others
      : [...others, { block, profile: value === "none" ? null : value }],
  });
}

/** Kinds a scenario can short: a load to the return, a series element as a bypass. */
const SHORTABLE = new Set([
  "Load",
  "Cable",
  "Fuse",
  "Shunt",
  "Connector",
  "Oring",
  "HotSwap",
]);

export const canShort = (kind: string): boolean => SHORTABLE.has(kind);

/**
 * A block stays "scheme" (as drawn), or is switched "on", "off" or "short" by the scenario.
 * A short is on: it replaces the load, it is not removed by it.
 */
export function setSwitch(scenario: Scenario, block: string, value: string): Op {
  const others = (scenario.switches ?? []).filter((s) => s.block !== block);
  return set(scenario, {
    switches: value === "scheme" ? others : [...others, {
      block,
      on: value === "on" || value === "short",
      short: value === "short",
    }],
  });
}
