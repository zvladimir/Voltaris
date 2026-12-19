// State of the MCP server for the settings dialog and the status bar. The settings themselves
// live in the core (a file in the config folder), not in the browser.
import { create } from "zustand";
import * as ipc from "./ipc";
import type { McpConfig, McpStatus } from "./ipc";

type McpState = {
  status: McpStatus | null;
  /** An agent is talking to the server. */
  connected: boolean;
  /** The token is shown only while the user asks for it. */
  load: () => Promise<void>;
  save: (config: McpConfig) => Promise<void>;
  newToken: () => Promise<void>;
  setConnected: (connected: boolean) => void;
};

export const useMcp = create<McpState>((set) => ({
  status: null,
  connected: false,
  load: async () => {
    const status = await ipc.getMcpStatus();
    set({ status, connected: status.connected });
  },
  save: async (config) => {
    const status = await ipc.setMcpConfig(config);
    set({ status, connected: status.connected });
  },
  newToken: async () => {
    const status = await ipc.newMcpToken();
    set({ status, connected: status.connected });
  },
  setConnected: (connected) => set({ connected }),
}));
