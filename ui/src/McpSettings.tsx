import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AccessMode } from "./ipc";
import { validPort } from "./mcpPort";
import { useMcp } from "./mcpStore";

const MODES: AccessMode[] = ["ReadOnly", "ReadCalculate", "Edit"];

/** The settings tab of the MCP server: switch, port, what the agent may do, and the token. */
export default function McpSettings() {
  const { t } = useTranslation();
  const status = useMcp((s) => s.status);
  const connected = useMcp((s) => s.connected);
  const [port, setPort] = useState("");
  const [folder, setFolder] = useState("");
  const [shown, setShown] = useState(false);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    void useMcp.getState().load();
  }, []);
  useEffect(() => {
    if (!status) return;
    setPort(String(status.config.port));
    setFolder(status.config.project_dir ?? "");
  }, [status?.config.port, status?.config.project_dir]);

  if (!status) return null;
  const { config } = status;
  const save = (change: Partial<typeof config>) =>
    void useMcp.getState().save({ ...config, ...change });
  const portOk = validPort(port) !== null;
  const secret = (text: string) => text.replace(config.token, "••••••••");
  const command = status.command;

  return (
    <>
      <p className="setting-note">{t("mcp.intro")}</p>
      <label className="setting" title={t("help.mcp.enabled")}>
        <span>{t("mcp.enabled")}</span>
        <input
          type="checkbox"
          checked={config.enabled}
          onChange={(e) => save({ enabled: e.target.checked })}
        />
      </label>
      <div className="setting" title={t("help.mcp.state")}>
        {t("mcp.state")}
        <span className={`mcp-state ${status.running ? "on" : ""}`}>
          {status.problem
            ? t(`mcp.problems.${status.problem}`)
            : status.running
            ? connected ? t("mcp.connected") : t("mcp.waiting")
            : t("mcp.off")}
        </span>
      </div>
      <label className="setting" title={t("help.mcp.port")}>
        <span>{t("mcp.port")}</span>
        <input
          type="text"
          inputMode="numeric"
          className={portOk ? "" : "invalid"}
          value={port}
          onChange={(e) => setPort(e.target.value)}
          onBlur={() => {
            const n = validPort(port);
            if (n !== null && n !== config.port) save({ port: n });
            else setPort(String(config.port));
          }}
        />
      </label>
      <label className="setting" title={t("help.mcp.mode")}>
        <span>{t("mcp.mode")}</span>
        <select
          value={config.mode}
          onChange={(e) => save({ mode: e.target.value as AccessMode })}
        >
          {MODES.map((m) => <option key={m} value={m}>{t(`mcp.modes.${m}`)}</option>)}
        </select>
      </label>
      <p className="setting-note">{t(`mcp.modeHint.${config.mode}`)}</p>
      <label className="setting" title={t("help.mcp.folder")}>
        <span>{t("mcp.folder")}</span>
        <input
          type="text"
          value={folder}
          placeholder={t("mcp.folderNone")}
          onChange={(e) => setFolder(e.target.value)}
          onBlur={() => {
            const next = folder.trim() === "" ? null : folder.trim();
            if (next !== config.project_dir) save({ project_dir: next });
          }}
        />
      </label>
      <div className="setting" title={t("help.mcp.token")}>
        <span>{t("mcp.token")}</span>
        <span className="mcp-buttons">
          <button onClick={() => setShown(!shown)}>
            {shown ? t("mcp.hide") : t("mcp.show")}
          </button>
          <button onClick={() => void useMcp.getState().newToken()}>
            {t("mcp.newToken")}
          </button>
        </span>
      </div>
      <p className="setting-note">{t("mcp.commandHint")}</p>
      <pre className="mcp-command">{shown ? command : secret(command)}</pre>
      <div className="setting">
        <span />
        <button
          onClick={() => {
            void navigator.clipboard.writeText(command).then(() => {
              setCopied(true);
              setTimeout(() => setCopied(false), 1500);
            });
          }}
        >
          {copied ? t("mcp.copied") : t("mcp.copy")}
        </button>
      </div>
      <p className="setting-note">{t("mcp.safety")}</p>
    </>
  );
}
