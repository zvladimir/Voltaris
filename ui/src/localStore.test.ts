import { assertEquals } from "jsr:@std/assert@1";
import { readFlags, readJson, readText, remove, writeJson, writeText } from "./localStore.ts";

function fake(initial: Record<string, string> = {}, failing = false): Storage {
  const data = new Map(Object.entries(initial));
  const boom = () => {
    if (failing) throw new Error("storage is full");
  };
  return {
    getItem: (k: string) => (boom(), data.get(k) ?? null),
    setItem: (k: string, v: string) => (boom(), void data.set(k, v)),
    removeItem: (k: string) => (boom(), void data.delete(k)),
  } as unknown as Storage;
}

function using(storage: Storage, body: () => void) {
  const before = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
  Object.defineProperty(globalThis, "localStorage", { value: storage, configurable: true });
  try {
    body();
  } finally {
    if (before) Object.defineProperty(globalThis, "localStorage", before);
    else delete (globalThis as { localStorage?: Storage }).localStorage;
  }
}

Deno.test("what was written is read back", () =>
  using(fake(), () => {
    writeJson("k", { a: 1 });
    assertEquals(readJson("k"), { a: 1 });
    writeText("t", "x");
    assertEquals(readText("t"), "x");
    remove("t");
    assertEquals(readText("t"), null);
  }));

Deno.test("text that is not JSON gives the fallback, not an error", () =>
  using(fake({ k: "{broken" }), () => {
    assertEquals(readJson("k"), null);
    assertEquals(readFlags("k"), {});
  }));

Deno.test("flags keep only booleans", () =>
  using(fake({ k: '{"a":true,"b":"yes","c":false}' }), () => {
    assertEquals(readFlags("k"), { a: true, c: false });
  }));

Deno.test("a storage that throws changes nothing and breaks nothing", () =>
  using(fake({}, true), () => {
    writeJson("k", 1);
    assertEquals(readJson("k"), null);
    remove("k");
  }));
