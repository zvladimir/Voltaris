import { assertEquals } from "jsr:@std/assert@1";
import {
  parseInline,
  parseMarkdown,
  prefixLines,
  wrapSelection,
} from "./markdown.ts";

Deno.test("inline styles, code and references", () => {
  assertEquals(parseInline("a **b** *c* `d` {e}"), [
    { text: "a " },
    { text: "b", bold: true },
    { text: " " },
    { text: "c", italic: true },
    { text: " " },
    { text: "d", code: true },
    { text: " " },
    { text: "e", ref: true },
  ]);
});

Deno.test("styles nest and carry into references", () => {
  assertEquals(parseInline("**bold *and italic* {v}**"), [
    { text: "bold ", bold: true },
    { text: "and italic", bold: true, italic: true },
    { text: " ", bold: true },
    { text: "v", bold: true, ref: true },
  ]);
});

Deno.test("escapes and unclosed marks stay literal", () => {
  assertEquals(parseInline("\\*not italic\\* and \\{x\\}"), [{
    text: "*not italic* and {x}",
  }]);
  assertEquals(
    parseInline("2 * 3 = 6"),
    [{ text: "2 * 3 = 6" }],
    "a star followed by a space is not a mark",
  );
  assertEquals(parseInline("**open"), [{ text: "**open" }]);
  assertEquals(parseInline("`open"), [{ text: "`open" }]);
  assertEquals(parseInline("{open"), [{ text: "{open" }]);
  assertEquals(parseInline("{}"), [{ text: "{}" }]);
});

Deno.test("code and references are not parsed for styles", () => {
  assertEquals(parseInline("`**x**`"), [{ text: "**x**", code: true }]);
  assertEquals(parseInline("{a*b}"), [{ text: "a*b", ref: true }]);
});

Deno.test("lines: headings, bullets, paragraphs and gaps", () => {
  const lines = parseMarkdown(
    "# Title\n## Sub\n### Third\n- one\n* two\ntext {x}\n\n#nospace",
  );
  assertEquals(lines.map((l) => l.kind), [
    "h1",
    "h2",
    "h3",
    "li",
    "li",
    "p",
    "gap",
    "p",
  ]);
  assertEquals(lines[0].runs, [{ text: "Title" }]);
  assertEquals(lines[3].runs, [{ text: "one" }]);
  assertEquals(lines[5].runs, [{ text: "text " }, { text: "x", ref: true }]);
  assertEquals(
    lines[7].runs,
    [{ text: "#nospace" }],
    "a heading needs a space",
  );
});

Deno.test("markup in text is never turned into html", () => {
  const [line] = parseMarkdown("<script>alert(1)</script>");
  assertEquals(line.runs, [{ text: "<script>alert(1)</script>" }]);
});

Deno.test("wrapping a selection toggles the marks", () => {
  assertEquals(wrapSelection("say hi now", 4, 6, "**"), {
    value: "say **hi** now",
    start: 6,
    end: 8,
  });
  assertEquals(wrapSelection("say **hi** now", 6, 8, "**"), {
    value: "say hi now",
    start: 4,
    end: 6,
  });
  assertEquals(wrapSelection("", 0, 0, "*"), { value: "**", start: 1, end: 1 });
});

Deno.test("prefixing lines toggles a bullet on every touched line", () => {
  assertEquals(prefixLines("a\nb\nc", 2, 3, "- ").value, "a\n- b\nc");
  assertEquals(prefixLines("a\nb\nc", 0, 5, "- ").value, "- a\n- b\n- c");
  assertEquals(prefixLines("- a\n- b", 0, 7, "- ").value, "a\nb");
  assertEquals(prefixLines("a\nb", 0, 3, "# ").value, "# a\n# b");
});
