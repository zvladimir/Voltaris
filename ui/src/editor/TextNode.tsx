import { type NodeProps, NodeResizer } from "@xyflow/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import RichText from "../RichText";
import { useStore } from "../store";
import { useTextContext } from "../textContext";
import type { TextNodeT } from "./types";

/** A formatted text field: double-click to edit it in place, drag the body to move it. */
export default function TextNode({ data, selected }: NodeProps<TextNodeT>) {
  const { t } = useTranslation();
  const { text } = data;
  const ctx = useTextContext();
  const { apply } = useStore.getState();
  const [draft, setDraft] = useState<string | null>(null);
  const commit = (value: string) => {
    setDraft(null);
    if (value !== text.text) {
      void apply({
        SetText: { id: text.id, text: { ...text, text: value }, pos: null },
      });
    }
  };
  return (
    <div
      className={selected ? "text-node selected" : "text-node"}
      style={{ fontSize: text.font_size ?? 14 }}
      onDoubleClick={() => setDraft(text.text)}
    >
      <NodeResizer
        isVisible={selected}
        minWidth={60}
        minHeight={32}
        onResizeEnd={(_, p) =>
          void apply({
            SetText: {
              id: text.id,
              text: {
                ...text,
                width: Math.round(p.width),
                height: Math.round(p.height),
              },
              pos: { x: p.x, y: p.y },
            },
          })}
      />
      {draft !== null
        ? (
          <textarea
            className="nodrag nowheel text-edit"
            autoFocus
            value={draft}
            spellCheck={false}
            onChange={(e) => setDraft(e.target.value)}
            onBlur={(e) => commit(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") setDraft(null);
              e.stopPropagation(); // typing must not trigger canvas shortcuts
            }}
          />
        )
        : text.text.trim() === ""
        ? <p className="hint">{t("textw.empty")}</p>
        : <RichText source={text.text} ctx={ctx} />}
    </div>
  );
}
