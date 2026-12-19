import { useTranslation } from "react-i18next";
import { manualIn } from "./manual";
import RichText from "./RichText";
import { type ShortcutId, shortcutLabel } from "./shortcuts";
import type { Context } from "./textvars";

/** The parts of the help, in the order they are shown. */
const SECTIONS = [
  "start",
  "window",
  "schematic",
  "blocks",
  "analysis",
  "ai",
  "settings",
  "support",
] as const;

/** The shortcuts worth listing; the keys come from the one table in shortcuts.ts. */
const SHORTCUTS: ShortcutId[] = [
  "calculate",
  "help",
  "quickAdd",
  "new",
  "open",
  "save",
  "saveAs",
  "undo",
  "redo",
  "copy",
  "cut",
  "paste",
  "duplicate",
  "delete",
  "selectAll",
  "group",
  "ungroup",
  "cloneGroup",
  "toggleLeft",
  "toggleRight",
  "bugReport",
];

/** No project is behind the help text: `{references}` are shown as written. */
const NO_CONTEXT: Context = {
  variables: [],
  variableValues: {},
  blocks: [],
  formulaValues: {},
  result: null,
};

/** The text of the help: the parts of the program, then the keyboard shortcuts. */
export default function HelpContent() {
  const { t, i18n } = useTranslation();
  const manual = manualIn(i18n.language);
  return (
    <>
      {SECTIONS.map((id) => (
        <section className="help-section" key={id}>
          <h3>{t(`manual.section.${id}.title`)}</h3>
          <RichText source={t(`manual.section.${id}.body`)} ctx={NO_CONTEXT} />
        </section>
      ))}
      {manual && (
        <section className="help-section help-manual">
          <RichText source={manual} ctx={NO_CONTEXT} />
        </section>
      )}
      <section className="help-section">
        <h3>{t("manual.shortcuts")}</h3>
        <table className="help-keys">
          <tbody>
            {SHORTCUTS.map((id) => {
              const keys = shortcutLabel(id);
              return keys && (
                <tr key={id}>
                  <td>{t(`manual.shortcut.${id}`)}</td>
                  <td><kbd>{keys}</kbd></td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </section>
    </>
  );
}
