// Keeping the state in step with the core when something other than a command changes it: sweep
// progress (events of the job manager) and an agent editing through MCP. Both arrive in bursts, so
// the state is read again at most once per interval while they come.

import { onMcpDocChanged, onRunsChanged } from "../ipc";

/** Sweep progress: refetch at most this often while events come. */
export const RUNS_REFRESH_MS = 200;
/** Edits of an agent: read the state again at most this often while they come. */
export const MCP_RELOAD_MS = 150;

/** Calls `action` at most once per `ms` after `subscribe`'s listener fires. */
function throttled(
  subscribe: (listener: () => void) => Promise<() => void>,
  ms: number,
  action: () => void,
): () => void {
  let timer: ReturnType<typeof setTimeout> | null = null;
  let unlisten: (() => void) | null = null;
  let disposed = false;
  void subscribe(() => {
    if (timer !== null) return;
    timer = setTimeout(() => {
      timer = null;
      action();
    }, ms);
  })
    .then((fn) => (disposed ? fn() : (unlisten = fn)))
    .catch(() => undefined); // not in a Tauri window (tests, a browser)
  return () => {
    disposed = true;
    unlisten?.();
    if (timer !== null) clearTimeout(timer);
  };
}

/** Starts both listeners; returns the function that stops them. */
export function startDocSync(
  actions: { refreshRuns: () => void; reload: () => void },
): () => void {
  const stops = [
    throttled(onRunsChanged, RUNS_REFRESH_MS, actions.refreshRuns),
    throttled(onMcpDocChanged, MCP_RELOAD_MS, actions.reload),
  ];
  return () => stops.forEach((stop) => stop());
}
