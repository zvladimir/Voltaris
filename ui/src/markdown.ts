// A small Markdown subset for text fields: headings (#, ##, ###), bullet lines (- or *),
// **bold**, *italic*, `code`, {references} and \escapes. Every line is its own block; an empty
// line is a gap. The parser builds plain data, no HTML, so a text can never inject markup.

export type Run = {
  text: string;
  bold?: boolean;
  italic?: boolean;
  code?: boolean;
  /** A `{reference}`: `text` is what is between the braces. */
  ref?: boolean;
};

export type Line = {
  kind: "h1" | "h2" | "h3" | "p" | "li" | "gap";
  runs: Run[];
};

type Style = { bold?: boolean; italic?: boolean };

/** Splits one line of text into styled runs. */
export function parseInline(src: string, style: Style = {}): Run[] {
  const runs: Run[] = [];
  let text = "";
  const flush = () => {
    if (text !== "") runs.push({ text, ...style });
    text = "";
  };
  let i = 0;
  while (i < src.length) {
    const c = src[i];
    if (c === "\\" && i + 1 < src.length) {
      text += src[i + 1];
      i += 2;
      continue;
    }
    if (c === "`") {
      const end = src.indexOf("`", i + 1);
      if (end > i + 1) {
        flush();
        runs.push({ text: src.slice(i + 1, end), ...style, code: true });
        i = end + 1;
        continue;
      }
    }
    if (c === "{") {
      const end = src.indexOf("}", i + 1);
      if (end > i + 1) {
        flush();
        runs.push({ text: src.slice(i + 1, end), ...style, ref: true });
        i = end + 1;
        continue;
      }
    }
    if (src.startsWith("**", i)) {
      const end = src.indexOf("**", i + 2);
      if (end > i + 2) {
        flush();
        runs.push(
          ...parseInline(src.slice(i + 2, end), { ...style, bold: true }),
        );
        i = end + 2;
        continue;
      }
    }
    if (c === "*" && src[i + 1] !== " " && src[i + 1] !== "*") {
      // The closing star must not be half of a `**`.
      let end = i + 1;
      while ((end = src.indexOf("*", end)) !== -1 && src[end + 1] === "*") {
        end += 2;
      }
      if (end > i + 1) {
        flush();
        runs.push(
          ...parseInline(src.slice(i + 1, end), { ...style, italic: true }),
        );
        i = end + 1;
        continue;
      }
    }
    text += c;
    i += 1;
  }
  flush();
  return runs;
}

export function parseMarkdown(src: string): Line[] {
  return src.split("\n").map((raw): Line => {
    const line = raw.replace(/\s+$/, "");
    if (line.trim() === "") return { kind: "gap", runs: [] };
    const heading = /^(#{1,3})\s+(.*)$/.exec(line);
    if (heading) {
      return {
        kind: `h${heading[1].length}` as Line["kind"],
        runs: parseInline(heading[2]),
      };
    }
    const item = /^\s*[-*]\s+(.*)$/.exec(line);
    if (item) return { kind: "li", runs: parseInline(item[1]) };
    return { kind: "p", runs: parseInline(line) };
  });
}

/** Wraps the selected text of `value` with `mark` on both sides (or removes the marks again). */
export function wrapSelection(
  value: string,
  start: number,
  end: number,
  mark: string,
): { value: string; start: number; end: number } {
  const before = value.slice(0, start);
  const sel = value.slice(start, end);
  const after = value.slice(end);
  if (before.endsWith(mark) && after.startsWith(mark)) {
    return {
      value: before.slice(0, -mark.length) + sel + after.slice(mark.length),
      start: start - mark.length,
      end: end - mark.length,
    };
  }
  return {
    value: before + mark + sel + mark + after,
    start: start + mark.length,
    end: end + mark.length,
  };
}

/** Puts `prefix` at the start of every line the selection touches (toggling it off if all have it). */
export function prefixLines(
  value: string,
  start: number,
  end: number,
  prefix: string,
): { value: string; start: number; end: number } {
  const from = value.lastIndexOf("\n", start - 1) + 1;
  const toRaw = value.indexOf("\n", end);
  const to = toRaw === -1 ? value.length : toRaw;
  const lines = value.slice(from, to).split("\n");
  const all = lines.every((l) => l.startsWith(prefix));
  const next = lines.map((l) => (all ? l.slice(prefix.length) : prefix + l));
  const body = next.join("\n");
  const delta = body.length - (to - from);
  return {
    value: value.slice(0, from) + body + value.slice(to),
    start: Math.max(from, start + (all ? -prefix.length : prefix.length)),
    end: end + delta,
  };
}
