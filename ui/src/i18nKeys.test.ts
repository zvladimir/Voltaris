// The texts of the window are looked up by string keys, which no compiler checks. This test reads
// the sources and the English texts and checks that they agree.

import { assert, assertEquals } from "jsr:@std/assert@1";
import en from "./locales/en.json" with { type: "json" };
import eo from "./locales/eo.json" with { type: "json" };
import ru from "./locales/ru.json" with { type: "json" };

const SRC = new URL(".", import.meta.url);

function* sources(dir: URL): Generator<URL> {
  for (const entry of Deno.readDirSync(dir)) {
    const url = new URL(entry.name + (entry.isDirectory ? "/" : ""), dir);
    if (entry.isDirectory) yield* sources(url);
    else if (/\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name)) yield url;
  }
}

/** Every dotted path of the English texts that ends in a string. */
function leaves(node: unknown, prefix = ""): string[] {
  if (typeof node === "string") return [prefix];
  if (node === null || typeof node !== "object") return [];
  return Object.entries(node).flatMap(([k, v]) => leaves(v, prefix ? `${prefix}.${k}` : k));
}

const KEYS = new Set(leaves(en));

/** A plural form at the end of a key: `tree.blocks_few` -> `tree.blocks`. */
const PLURAL = /_(zero|one|two|few|many|other)$/;
const base = (key: string) => key.replace(PLURAL, "");
const BASES = new Set([...KEYS].map(base));

/** The plural categories a language needs (English: one, other; Russian: one, few, many, other). */
const categories = (lng: string) =>
  new Intl.PluralRules(lng).resolvedOptions().pluralCategories;

/** Every string of `node` by its dotted path, for comparing a translation with the source. */
function texts(node: unknown, prefix = ""): Map<string, string> {
  if (typeof node === "string") return new Map([[prefix, node]]);
  if (node === null || typeof node !== "object") return new Map();
  return new Map(
    Object.entries(node).flatMap(([k, v]) =>
      [...texts(v, prefix ? `${prefix}.${k}` : k)]
    ),
  );
}

const PLACEHOLDER = /\{\{\s*[A-Za-z0-9_]+\s*\}\}/g;
const holes = (s: string) => s.match(PLACEHOLDER)?.sort().join(" ") ?? "";

/** A translation must have the source's texts, and each text the same placeholders. */
function checkTranslation(name: string, other: unknown) {
  const source = texts(en);
  const translated = texts(other);
  const sourceBases = new Set([...source.keys()].map(base));
  const translatedBases = new Set([...translated.keys()].map(base));
  assertEquals(
    [...sourceBases].filter((k) => !translatedBases.has(k)),
    [],
    `${name} lacks texts`,
  );
  assertEquals(
    [...translatedBases].filter((k) => !sourceBases.has(k)),
    [],
    `${name} has texts English does not`,
  );
  // A text that English gives plural forms must have every form this language needs.
  const plurals = [...sourceBases].filter((b) =>
    [...source.keys()].some((k) => k !== b && base(k) === b)
  );
  assertEquals(
    plurals
      .flatMap((b) => categories(name).map((c) => `${b}_${c}`))
      .filter((k) => !translated.has(k)),
    [],
    `${name} lacks plural forms`,
  );
  // The placeholders are kept, whatever the plural forms of the language are.
  const holesOf = (m: Map<string, string>, b: string) =>
    [...new Set([...m].filter(([k]) => base(k) === b).map(([, v]) => holes(v)))]
      .sort().join(" ");
  assertEquals(
    [...sourceBases].filter((b) =>
      holesOf(source, b) !== holesOf(translated, b)
    ),
    [],
    `${name} changes the placeholders`,
  );
}

Deno.test("Russian and Esperanto translate every English text", () => {
  checkTranslation("ru", ru);
  checkTranslation("eo", eo);
});


/** `t("a.b")` also finds the plural forms `a.b_one`, `a.b_few`, `a.b_other` ... */
const has = (key: string) => KEYS.has(key) || BASES.has(key);

Deno.test("every literal key of t(...) has an English text", () => {
  const missing: string[] = [];
  for (const file of sources(SRC)) {
    const text = Deno.readTextFileSync(file);
    for (const m of text.matchAll(/\bt\(\s*"([A-Za-z0-9_.]+)"/g)) {
      if (!has(m[1])) missing.push(`${file.pathname.split("/ui/src/")[1]}: ${m[1]}`);
    }
  }
  assertEquals(missing, []);
});

/** The members of a string union exported by the generated bindings. */
function union(name: string): string[] {
  const text = Deno.readTextFileSync(new URL("bindings.ts", SRC));
  const m = text.match(new RegExp(`export type ${name} =([^;]+);`));
  assert(m, `${name} is not in bindings.ts`);
  return [...m[1].matchAll(/"([A-Za-z0-9_]+)"/g)].map((x) => x[1]);
}

Deno.test("every kind of block has a name, every diagnostic code a text", () => {
  assertEquals(union("BlockKind").filter((k) => !has(`block.${k}`)), []);
  // Formula problems have their own texts (`formula.Parse`, ...), see diagnosticRows.
  const codes = union("DiagCode");
  assertEquals(
    codes.filter((c) => !c.startsWith("Formula") && !has(`diag.${c}`)),
    [],
  );
  assertEquals(
    codes.filter((c) => c.startsWith("Formula") && !has(`formula.${c.slice(7)}`)),
    [],
  );
});

Deno.test("every problem code has a fix hint", () => {
  const families: [string, string[]][] = [
    ["diag", union("DiagCode").filter((c) => !c.startsWith("Formula"))],
    ["finding", union("FindingCode")],
    ["formula", union("FormulaCode")],
    ["run", union("CaseErrorCode")],
  ];
  const missing = families.flatMap(([family, codes]) =>
    codes.filter((c) => !has(`hint.${family}.${c}`)).map((c) => `${family}.${c}`)
  );
  assertEquals(missing, []);
});
