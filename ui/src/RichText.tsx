import { Fragment } from "react";
import { type Line, parseMarkdown } from "./markdown";
import { type Context, resolveRef } from "./textvars";

/** The Markdown subset of a text field as React elements, with `{references}` filled in. */
export default function RichText(
  { source, ctx }: { source: string; ctx: Context },
) {
  const lines = parseMarkdown(source);
  return (
    <>
      {lines.map((line, i) => <Row key={i} line={line} ctx={ctx} />)}
    </>
  );
}

function Row({ line, ctx }: { line: Line; ctx: Context }) {
  if (line.kind === "gap") return <div className="md-gap" />;
  const runs = line.runs.map((run, i) => {
    if (run.ref) {
      const r = resolveRef(run.text, ctx);
      return (
        <span
          key={i}
          className={r.ok ? "md-ref" : "md-ref bad"}
          title={r.ok ? `{${run.text}}` : `{${run.text}}: unknown`}
          style={style(run)}
        >
          {r.text}
        </span>
      );
    }
    const content = run.code ? <code>{run.text}</code> : run.text;
    return (
      <Fragment key={i}>
        {style(run) ? <span style={style(run)}>{content}</span> : content}
      </Fragment>
    );
  });
  switch (line.kind) {
    case "h1":
      return <div className="md-h1">{runs}</div>;
    case "h2":
      return <div className="md-h2">{runs}</div>;
    case "h3":
      return <div className="md-h3">{runs}</div>;
    case "li":
      return <div className="md-li">{runs}</div>;
    default:
      return <div className="md-p">{runs}</div>;
  }
}

function style(
  run: { bold?: boolean; italic?: boolean },
): React.CSSProperties | undefined {
  if (!run.bold && !run.italic) return undefined;
  return {
    fontWeight: run.bold ? 700 : undefined,
    fontStyle: run.italic ? "italic" : undefined,
  };
}
