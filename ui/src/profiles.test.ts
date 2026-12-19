import { assertEquals } from "jsr:@std/assert@1";
import {
  defaultShape,
  KINDS,
  kindOf,
  naturalHorizon,
  sequenceToText,
  statesToText,
  tableToText,
  textToSequence,
  textToStates,
  textToTable,
} from "./profiles.ts";
import type { LoadProfile } from "./ipc.ts";

Deno.test("table text with units and prefixes", () => {
  assertEquals(textToTable("0 0.5\n2s 3W\n500m, 1", "W"), [
    { t: 0, value: 0.5 },
    { t: 2, value: 3 },
    { t: 0.5, value: 1 },
  ]);
  assertEquals(textToTable("0 1\n1 2", "A"), [{ t: 0, value: 1 }, {
    t: 1,
    value: 2,
  }]);
  assertEquals(textToTable("1 2 3", "W"), null);
  assertEquals(textToTable("", "W"), null);
  assertEquals(textToTable("1 5V", "W"), null, "wrong unit");
  assertEquals(
    tableToText([{ t: 0, value: 0.1 }, { t: 2.5, value: 3 }]),
    "0 0.1\n2.5 3",
  );
});

Deno.test("states and sequence round trip and refer to states by name", () => {
  const states = textToStates("sleep = 10m\nactive = 1.2", "W")!;
  assertEquals(states, [{ name: "sleep", value: 0.01 }, {
    name: "active",
    value: 1.2,
  }]);
  assertEquals(statesToText(states), "sleep = 0.01\nactive = 1.2");
  const seq = textToSequence("sleep 2s\nactive 500m", states)!;
  assertEquals(seq, [{ state: 0, duration: 2 }, { state: 1, duration: 0.5 }]);
  assertEquals(sequenceToText(seq, states), "sleep 2\nactive 0.5");
  assertEquals(textToSequence("unknown 1s", states), null);
  assertEquals(textToSequence("sleep", states), null);
  assertEquals(textToStates("a = 1\na = 2", "W"), null, "duplicate names");
  assertEquals(textToStates("= 1", "W"), null);
});

Deno.test("natural horizon", () => {
  const p = (shape: LoadProfile["shape"]): LoadProfile => ({
    id: "x",
    name: "",
    quantity: "Power",
    shape,
  });
  assertEquals(naturalHorizon(p({ Constant: { value: 1 } })), 1);
  assertEquals(
    naturalHorizon(
      p({
        Table: {
          points: [{ t: 0, value: 1 }, { t: 8, value: 2 }],
          interpolation: "Linear",
        },
      }),
    ),
    8,
  );
  assertEquals(
    naturalHorizon(
      p({ Periodic: { period: 0.5, duty: 0.5, low: 0, high: 1, delay: 1 } }),
    ),
    6,
  );
  assertEquals(
    naturalHorizon(
      p({
        States: {
          states: [{ name: "a", value: 1 }],
          sequence: [{ state: 0, duration: 2 }, { state: 0, duration: 1 }],
          repeat: true,
        },
      }),
    ),
    9,
  );
});

Deno.test("every kind of shape has a default that reads back as that kind", () => {
  for (const quantity of ["Power", "Current"] as const) {
    for (const kind of KINDS) {
      assertEquals(kindOf(defaultShape(kind, quantity)), kind);
    }
  }
});
