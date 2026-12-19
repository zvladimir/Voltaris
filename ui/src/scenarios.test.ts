import { assertEquals } from "jsr:@std/assert@1";
import { rangedParams, setPick, setProfileRule, setSwitch, standardScenarios } from "./scenarios.ts";
import type { Project, Scenario } from "./ipc.ts";

const range = { min: 1, max: 2 };
const project = {
  blocks: [
    { id: "s", name: "Bat", kind: "Source", ranges: { voltage: range } },
    { id: "l", name: "Mcu", kind: "Load", ranges: { power: range, current: range } },
    { id: "c", name: "Buck", kind: "Converter", ranges: { efficiency: range } },
    { id: "x", name: "Plain", kind: "Load", ranges: {} },
  ],
} as unknown as Project;

const names = { lowInput: "Low", highInput: "High", maxLoad: "Load", worst: "Worst" };

Deno.test("ranged parameters are listed block by block, keys sorted", () => {
  assertEquals(
    rangedParams(project).map((r) => `${r.block.name}.${r.key}`),
    ["Bat.voltage", "Mcu.current", "Mcu.power", "Buck.efficiency"],
  );
});

Deno.test("corner scenarios pick the ends of source and load ranges", () => {
  let n = 0;
  const made = standardScenarios(project, names, () => `id${n++}`);
  assertEquals(made.map((s) => s.name), ["Low", "High", "Load", "Worst"]);
  assertEquals(made[0].picks, [{ block: "s", key: "voltage", pick: "Min" }]);
  assertEquals(made[2].picks.map((p) => p.pick), ["Max", "Max"]);
  // The worst case is low input with maximum load.
  assertEquals(made[3].picks.map((p) => `${p.block}.${p.key}.${p.pick}`), [
    "s.voltage.Min",
    "l.current.Max",
    "l.power.Max",
  ]);
  assertEquals(made.map((s) => s.id), ["id0", "id1", "id2", "id3"]);
});

Deno.test("a corner with nothing to pick is left out", () => {
  // Without a source there is no low or high input; the worst case is the maximum load alone.
  const onlyLoad = { blocks: [project.blocks[1]] } as unknown as Project;
  assertEquals(
    standardScenarios(onlyLoad, names).map((s) => s.name),
    ["Load", "Worst"],
  );
  const nothing = { blocks: [project.blocks[3]] } as unknown as Project;
  assertEquals(standardScenarios(nothing, names), []);
});

const scenario: Scenario = {
  id: "sc",
  name: "S",
  picks: [{ block: "s", key: "voltage", pick: "Min" }],
  profiles: [{ block: "l", profile: null }],
  switches: [{ block: "c", on: false }],
};
const picks = (op: unknown) =>
  (op as { SetScenario: { scenario: Scenario } }).SetScenario.scenario;

Deno.test("choosing replaces the entry of that parameter; Nom drops it", () => {
  assertEquals(picks(setPick(scenario, "s", "voltage", "Max")).picks, [
    { block: "s", key: "voltage", pick: "Max" },
  ]);
  assertEquals(picks(setPick(scenario, "s", "voltage", "Nom")).picks, []);
  assertEquals(picks(setPick(scenario, "l", "power", "Min")).picks.length, 2);
});

Deno.test("profile and switch rules replace or drop the entry of the block", () => {
  assertEquals(picks(setProfileRule(scenario, "l", "inherit")).profiles, []);
  assertEquals(picks(setProfileRule(scenario, "l", "p1")).profiles, [{ block: "l", profile: "p1" }]);
  assertEquals(picks(setProfileRule(scenario, "m", "none")).profiles.length, 2);
  assertEquals(picks(setSwitch(scenario, "c", "scheme")).switches, []);
  assertEquals(picks(setSwitch(scenario, "c", "on")).switches, [{ block: "c", on: true, short: false }]);
  assertEquals(
    picks(setSwitch(scenario, "c", "short")).switches,
    [{ block: "c", on: true, short: true }],
  );
  assertEquals(
    picks(setSwitch(scenario, "c", "off")).switches,
    [{ block: "c", on: false, short: false }],
  );
});
