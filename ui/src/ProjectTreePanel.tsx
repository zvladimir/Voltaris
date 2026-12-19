import { type ReactNode, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import Icon from "./Icons";
import type { BlockResult } from "./ipc";
import {
  buildTree,
  countBlocks,
  filterTree,
  type TreeKind,
  type TreeNode,
} from "./projectTree";
import { BIG_SCHEME } from "./editor/window";
import { readFlags, writeJson } from "./localStore";
import { useStore } from "./store";
import { formatPercent, formatSI } from "./units";

const FOLD_KEY = "voltaris.tree.v1";

/** Which branches are folded, remembered on this machine (not in the project). */
function useFolds(): [(id: string) => boolean, (id: string) => void] {
  const [closed, setClosed] = useState(() => readFlags(FOLD_KEY));
  const toggle = (id: string) => {
    const next = { ...closed, [id]: !closed[id] };
    setClosed(next);
    writeJson(FOLD_KEY, next);
  };
  return [(id) => !closed[id], toggle];
}

/** What is worth saying about a block next to its name: its share of the result. */
function rowValue(kind: TreeKind, r: BlockResult | undefined): string {
  if (!r) return "";
  if (kind === "converter" && r.eta != null) return formatPercent(r.eta);
  if (kind === "source" && r.p_out != null) {
    return formatSI(Math.abs(r.p_out), "W");
  }
  if (kind === "load" && r.p_in != null) return formatSI(r.p_in, "W");
  if (r.p_loss != null) return formatSI(r.p_loss, "W");
  return "";
}

/**
 * The project as a tree that follows the wires of the schematic: a block holds what is fed from
 * it. A click selects the block on the schematic; a branch folds with its arrow.
 */
export default function ProjectTree() {
  const { t } = useTranslation();
  const doc = useStore((s) => s.doc);
  const selected = useStore((s) => s.selection.nodes);
  const { focusBlock, setActiveScenario } = useStore.getState();
  const [query, setQuery] = useState("");
  const [isOpen, toggle] = useFolds();
  const project = doc?.project;

  // A tree of ten thousand blocks is ten thousand rows (and a tree of a mesh is as deep as the
  // mesh is long): a big scheme is searched by name instead, a screenful at a time.
  const big = (project?.blocks.length ?? 0) > BIG_SCHEME;
  const tree = useMemo(
    () => (project && !big ? buildTree(project) : []),
    [project?.blocks, project?.wires, project?.layout, big],
  );
  const matches = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!project || !big || q === "") return [];
    const out = [];
    for (const b of project.blocks) {
      if (b.name.toLowerCase().includes(q)) out.push(b);
      if (out.length >= 200) break;
    }
    return out;
  }, [project?.blocks, big, query]);
  const shown = useMemo(() => filterTree(tree, query), [tree, query]);
  const searching = query.trim() !== "";
  const open = (id: string) => searching || isOpen(id);

  const flagged = useMemo(() => {
    const ids = new Set<string>();
    for (const f of doc?.findings ?? []) if (f.block) ids.add(f.block);
    for (const d of doc?.result?.diagnostics ?? []) {
      if (d.block) ids.add(d.block);
    }
    return ids;
  }, [doc?.findings, doc?.result]);

  if (!doc || !project) return <aside className="project-tree" />;

  const results = doc.result?.blocks ?? {};
  const row = (n: TreeNode, depth: number): ReactNode => {
    const folded = n.children.length > 0 && !open(n.id);
    const off = results[n.id]?.off === true;
    return (
      <div key={`${n.id}${n.link ? "~" : ""}`}>
        <div
          className={`tr${selected.includes(n.id) ? " cur" : ""}${
            off ? " off" : ""
          }${n.link ? " ref" : ""}`}
          style={{ "--d": depth } as React.CSSProperties}
        >
          {n.children.length > 0
            ? (
              <button
                className="tw"
                aria-label={folded ? t("tree.unfold") : t("tree.fold")}
                aria-expanded={!folded}
                onClick={() => toggle(n.id)}
              >
                <span className={folded ? "chev" : "chev open"}>
                  <Icon name="chevron" />
                </span>
              </button>
            )
            : <span className="tw" />}
          <button
            className="tl"
            title={n.link ? t("tree.linked", { name: n.name }) : n.name}
            onClick={() => focusBlock(n.id)}
          >
            {n.link ? <Icon name="link" /> : (
              <span
                className="dot"
                style={{ background: `var(--kind-${n.kind})` }}
              />
            )}
            <span className="name">{n.name}</span>
            {flagged.has(n.id) && !n.link && (
              <span className="flag" title={t("tree.flagged")}>
                <Icon name="warning" />
              </span>
            )}
            <span className="v">
              {n.link ? t("tree.also") : rowValue(n.kind, results[n.id])}
            </span>
          </button>
        </div>
        {n.children.length > 0 && open(n.id) && (
          <div
            className="kids"
            style={{ backgroundPosition: `${15 + 12 * depth}px 0` }}
          >
            {n.children.map((c) => row(c, depth + 1))}
          </div>
        )}
      </div>
    );
  };

  const head = (id: string, label: string, body: ReactNode) => (
    <div key={id}>
      <div className="tr head" style={{ "--d": 1 } as React.CSSProperties}>
        <button
          className="tw"
          aria-label={isOpen(id) ? t("tree.fold") : t("tree.unfold")}
          aria-expanded={isOpen(id)}
          onClick={() => toggle(id)}
        >
          <span className={isOpen(id) ? "chev open" : "chev"}>
            <Icon name="chevron" />
          </span>
        </button>
        <button className="tl" onClick={() => toggle(id)}>
          <span className="name">{label}</span>
        </button>
      </div>
      {isOpen(id) && <div className="kids">{body}</div>}
    </div>
  );

  const widgets = [
    ...project.charts.map((c) => ({
      id: c.id,
      label: `${t("tree.chart")} · ${c.title}`,
    })),
    ...project.tables.map((x) => ({
      id: x.id,
      label: `${t("tree.table")} · ${x.title}`,
    })),
    ...project.pages.map((x) => ({
      id: x.id,
      label: `${t("tree.page")} · ${x.title}`,
    })),
    ...project.texts.map((x) => ({
      id: x.id,
      label: `${t("tree.text")} · ${x.text.split("\n")[0].slice(0, 24)}`,
    })),
  ];
  const leaf = (
    key: string,
    content: ReactNode,
    onClick?: () => void,
    cur = false,
  ) => (
    <div
      key={key}
      className={`tr${cur ? " cur" : ""}`}
      style={{ "--d": 2 } as React.CSSProperties}
    >
      <span className="tw" />
      <button className="tl" onClick={onClick}>{content}</button>
    </div>
  );

  return (
    <aside className="project-tree">
      <div className="filter">
        <Icon name="search" />
        <input
          type="search"
          placeholder={t("tree.filter")}
          aria-label={t("tree.filter")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </div>
      <div className="tree" role="tree">
        <div className="tree-rows">
          {project.blocks.length === 0
            ? <p className="hint">{t("tree.empty")}</p>
            : (
              <>
                <div className="tr root">
                  <span className="name">{project.name}</span>
                  <span className="v">
                    {t("tree.blocks", {
                      count: big ? project.blocks.length : countBlocks(tree),
                    })}
                  </span>
                </div>
                {big
                  ? (
                    <>
                      {query.trim() === "" && (
                        <p className="hint">{t("tree.big")}</p>
                      )}
                      {matches.map((b) => (
                        <div
                          key={b.id}
                          className="tr"
                          style={{ "--d": 1 } as React.CSSProperties}
                        >
                          <span className="tw" />
                          <button
                            className="tl"
                            onClick={() => focusBlock(b.id)}
                          >
                            <span className="name">{b.name}</span>
                          </button>
                        </div>
                      ))}
                      {matches.length === 200 && (
                        <p className="hint">{t("tree.more")}</p>
                      )}
                    </>
                  )
                  : shown.map((n) => row(n, 1))}
              </>
            )}
          {!searching && (
            <>
              {head(
                "sec:scenarios",
                t("tree.scenarios"),
                <>
                  {leaf(
                    "nominal",
                    <>
                      <span
                        className={`radio${
                          doc.active_scenario === null ? " on" : ""
                        }`}
                      />
                      <span className="name">{t("scenario.nominal")}</span>
                    </>,
                    () => void setActiveScenario(null),
                    doc.active_scenario === null,
                  )}
                  {project.scenarios.map((sc) =>
                    leaf(
                      sc.id,
                      <>
                        <span
                          className={`radio${
                            doc.active_scenario === sc.id ? " on" : ""
                          }`}
                        />
                        <span className="name">{sc.name}</span>
                      </>,
                      () => void setActiveScenario(sc.id),
                      doc.active_scenario === sc.id,
                    )
                  )}
                </>,
              )}
              {project.variables.length > 0 && head(
                "sec:variables",
                t("tree.variables"),
                project.variables.map((v) => {
                  const value = doc.variable_values?.[v.name] ?? v.value;
                  return leaf(
                    v.name,
                    <>
                      <span className="name">{v.name}</span>
                      <span className="v">
                        {value == null ? "—" : `${formatSI(value, v.unit)}`}
                      </span>
                    </>,
                  );
                }),
              )}
              {widgets.length > 0 && head(
                "sec:widgets",
                t("tree.widgets"),
                widgets.map((w) =>
                  leaf(
                    w.id,
                    <span className="name">{w.label}</span>,
                    () => focusBlock(w.id),
                    selected.includes(w.id),
                  )
                ),
              )}
            </>
          )}
        </div>
      </div>
    </aside>
  );
}
