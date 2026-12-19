import { assertEquals } from "jsr:@std/assert@1";
import { axisCount, type Draft, toAxis, VARIABLES } from "./sweeps.ts";
import type { Project } from "./ipc.ts";

const project = {
  blocks: [],
  variables: [{ name: "vbat", value: 12, unit: "V" }],
} as unknown as Project;

const draft = (over: Partial<Draft> = {}): Draft => ({
  block: "b",
  key: "voltage",
  start: "10",
  stop: "14",
  step: "2",
  ...over,
});

Deno.test("a valid draft becomes an axis in SI units and counts its points", () => {
  const axis = toAxis(draft(), project);
  assertEquals(axis, { block: "b", key: "voltage", start: 10, stop: 14, step: 2 });
  assertEquals(axisCount(axis!), 3);
});

Deno.test("a draft that is not a number, has no step or runs backwards is not an axis", () => {
  assertEquals(toAxis(draft({ start: "x" }), project), null);
  assertEquals(toAxis(draft({ step: "0" }), project), null);
  assertEquals(toAxis(draft({ start: "20" }), project), null);
});

Deno.test("an axis over a project variable reads its unit from the variable", () => {
  const axis = toAxis(draft({ block: VARIABLES, key: "vbat", start: "10", stop: "12", step: "1" }), project);
  assertEquals(axis && axisCount(axis), 3);
});
