import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { getNetlist } from "./ipc";
import { useStore } from "./store";

/** The SPICE text that is sent to ngspice for the current model and scenario (read-only). */
export default function NetlistPanel() {
  const { t } = useTranslation();
  // The hash covers everything the netlist depends on (scenario applied).
  const hash = useStore((s) => s.doc?.model_hash);
  const [text, setText] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let current = true;
    getNetlist().then(
      (netlist) => {
        if (!current) return;
        setText(netlist);
        setError(null);
      },
      (e) => {
        if (!current) return;
        setText("");
        setError(e instanceof Error ? e.message : String(e));
      },
    );
    return () => {
      current = false;
    };
  }, [hash]);

  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1200);
    } catch {
      // clipboard may be unavailable; the text can still be selected by hand
    }
  }

  return (
    <section className="tab-panel netlist-panel">
      <div className="netlist-bar">
        <h3>{t("netlist.title")}</h3>
        <span className="hint">{t("netlist.hint")}</span>
        <button
          title={t("help.netlist.copy")}
          onClick={() => void copy()}
          disabled={text === ""}
        >
          {copied ? t("netlist.copied") : t("netlist.copy")}
        </button>
      </div>
      {error
        ? <p className="field-error">{error}</p>
        : <pre className="netlist-text">{text}</pre>}
    </section>
  );
}
