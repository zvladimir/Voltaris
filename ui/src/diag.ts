/// <reference lib="dom" />
// A log of what the user did and what was slow, for finding the causes of a sluggish interface.
// It goes to the file `voltaris-ui.log` (see `log_ui` in src-tauri), a few lines at a time, and
// costs little: the events only count and note, and the writing is a background call.
//
// Lines look like `12345ms kind {"key":"value"}` (milliseconds since the page loaded):
//   down / up / key / wheel / click   what the user did, and what was under the pointer
//   drag                              pointer moves while a button is down, per 250 ms
//   perf                              once a second while interacting: frames per second, the
//                                     longest gap between frames, nodes in the DOM, zoom
//   stall-js / stall-frame            the page did not respond for a while (JS blocked, or no
//                                     frame drawn), with the events just before
//   ipc                               a call of the core, with its duration
//   select / move / dragnode          the editor's own events

import { commands } from "./bindings";
import { useStore } from "./store";

const T0 = performance.now();
const stamp = () => Math.round(performance.now() - T0);

let buffer: string[] = [];
let flushTimer: number | undefined;

function flush() {
  flushTimer = undefined;
  if (buffer.length === 0) return;
  const lines = buffer;
  buffer = [];
  // A failing log must never disturb the work.
  commands.logUi(lines).catch(() => undefined);
}

/** The last events, kept in memory to tell what came just before a stall. */
const recent: { at: number; text: string }[] = [];

export function log(kind: string, data?: Record<string, unknown>) {
  const text = data ? `${kind} ${JSON.stringify(data)}` : kind;
  buffer.push(`${stamp()}ms ${text}`);
  // The stall lines carry the events before them, so they are not kept as events themselves
  // (they would nest into each other without end).
  if (!kind.startsWith("stall") && kind !== "perf") {
    recent.push({ at: performance.now(), text: text.slice(0, 120) });
    if (recent.length > 40) recent.shift();
  }
  flushTimer ??= window.setTimeout(flush, 300);
}

/** A short description of an element: what the user pointed at. */
function describe(target: EventTarget | null): string {
  let el = target instanceof Element ? target : null;
  for (let depth = 0; el && depth < 8; depth++, el = el.parentElement) {
    const cls = typeof el.className === "string" ? el.className : "";
    const part = (name: string) => cls.includes(name);
    if (part("react-flow__handle")) return "handle";
    if (part("react-flow__node")) {
      return `node#${el.getAttribute("data-id")?.slice(0, 8) ?? "?"}`;
    }
    if (part("react-flow__edge")) return "edge";
    if (part("react-flow__nodesselection")) return "selected-group";
    if (part("react-flow__selection")) return "selection-rect";
    if (part("react-flow__minimap")) return "minimap";
    if (part("react-flow__controls")) return "controls";
    if (part("react-flow__pane")) return "empty-field";
    if (el.matches("button, [role=tab], select, input, textarea, summary")) {
      const label = el.getAttribute("aria-label") ?? el.getAttribute("title") ??
        el.textContent ?? "";
      return `${el.tagName.toLowerCase()}:${label.trim().slice(0, 30)}`;
    }
    if (part("inspector")) return "inspector";
    if (part("library")) return "library";
  }
  const t = target instanceof Element ? target : null;
  return t ? `${t.tagName.toLowerCase()}.${String(t.className).slice(0, 30)}` : "?";
}

/** How much the editor draws now, and how far in it is. */
function scene() {
  const viewport = document.querySelector<HTMLElement>(".react-flow__viewport");
  const m = /scale\(([\d.]+)\)/.exec(viewport?.style.transform ?? "");
  return {
    domNodes: document.querySelectorAll(".react-flow__node").length,
    domEdges: document.querySelectorAll(".react-flow__edge").length,
    zoom: m ? Number(m[1]) : null,
  };
}

/**
 * The commands of the core, each logging how long it took (the layer in `ipc.ts` uses these).
 * Tauri does not let its own call function be replaced, so the commands are wrapped here.
 */
export function timedCommands<T extends object>(commands: T): T {
  return new Proxy(commands, {
    get(target, key, receiver) {
      const value = Reflect.get(target, key, receiver);
      if (typeof value !== "function" || key === "logUi") return value;
      return (...args: unknown[]) => {
        const started = performance.now();
        const done = (failed?: string) =>
          log("ipc", {
            cmd: String(key),
            ms: Math.round(performance.now() - started),
            failed,
          });
        let result: unknown;
        try {
          result = value.apply(target, args);
        } catch (e) {
          done(String(e).slice(0, 100));
          throw e;
        }
        if (result instanceof Promise) {
          result.then(() => done(), (e) => done(String(e).slice(0, 100)));
        }
        return result;
      };
    },
  });
}

let installed = false;

/**
 * Starts the log. Call once, before the first render. It never throws: a log that breaks the
 * start of the application is worse than none.
 */
export function installDiag() {
  if (installed) return;
  installed = true;
  try {
    install();
  } catch (e) {
    try {
      log("diag-failed", { error: String(e).slice(0, 200) });
    } catch {
      // nothing more to do
    }
  }
}

function install() {
  window.addEventListener("error", (e) => {
    log("error", { message: e.message, at: `${e.filename}:${e.lineno}` });
  });
  window.addEventListener("unhandledrejection", (e) => {
    log("rejection", { reason: String(e.reason).slice(0, 200) });
  });

  log("page", {
    agent: navigator.userAgent.slice(0, 120),
    screen: `${window.innerWidth}x${window.innerHeight}`,
  });

  // --- what the user does
  let down: { button: number; what: string; at: number } | null = null;
  let moves = 0;
  let maxMoveGap = 0;
  let lastMove = 0;
  let dragTimer: number | undefined;
  const endDragSummary = () => {
    if (moves > 0) {
      log("drag", {
        button: down?.button,
        what: down?.what,
        moves,
        maxGapMs: Math.round(maxMoveGap),
      });
    }
    moves = 0;
    maxMoveGap = 0;
    dragTimer = undefined;
  };
  let lastInput = 0;
  const input = () => (lastInput = performance.now());

  window.addEventListener("pointerdown", (e) => {
    input();
    down = { button: e.button, what: describe(e.target), at: performance.now() };
    lastMove = performance.now();
    log("down", {
      button: e.button,
      what: down.what,
      x: Math.round(e.clientX),
      y: Math.round(e.clientY),
      ...scene(),
    });
  }, true);
  window.addEventListener("pointerup", (e) => {
    input();
    endDragSummary();
    log("up", {
      button: e.button,
      heldMs: down ? Math.round(performance.now() - down.at) : null,
    });
    down = null;
  }, true);
  window.addEventListener("pointermove", () => {
    if (!down) return;
    input();
    const now = performance.now();
    maxMoveGap = Math.max(maxMoveGap, now - lastMove);
    lastMove = now;
    moves++;
    dragTimer ??= window.setTimeout(endDragSummary, 250);
  }, true);
  let wheels = 0;
  let wheelTimer: number | undefined;
  window.addEventListener("wheel", (e) => {
    input();
    wheels++;
    wheelTimer ??= window.setTimeout(() => {
      log("wheel", { events: wheels, what: describe(e.target), ...scene() });
      wheels = 0;
      wheelTimer = undefined;
    }, 250);
  }, { capture: true, passive: true });
  window.addEventListener("contextmenu", (e) => {
    log("contextmenu", { what: describe(e.target) });
  }, true);
  window.addEventListener("click", (e) => {
    log("click", { what: describe(e.target) });
  }, true);
  window.addEventListener("keydown", (e) => {
    input();
    const typing = e.target instanceof HTMLInputElement ||
      e.target instanceof HTMLTextAreaElement;
    // What is typed into a field is not logged, only that something was.
    log("key", {
      key: typing && e.key.length === 1 ? "<char>" : e.key,
      ctrl: e.ctrlKey || undefined,
      shift: e.shiftKey || undefined,
      where: describe(e.target),
    });
  }, true);

  // --- when the page does not respond
  let lastTick = performance.now();
  window.setInterval(() => {
    const now = performance.now();
    const late = now - lastTick - 100;
    lastTick = now;
    if (late > 120) {
      log("stall-js", {
        lateMs: Math.round(late),
        before: recent.slice(-6).map((r) => `${Math.round(r.at - T0)}:${r.text}`),
      });
    }
  }, 100);

  let frames = 0;
  let maxGap = 0;
  let lastFrame = performance.now();
  let windowStart = lastFrame;
  const frame = (now: number) => {
    const gap = now - lastFrame;
    lastFrame = now;
    frames++;
    maxGap = Math.max(maxGap, gap);
    if (gap > 120 && !document.hidden) {
      log("stall-frame", {
        gapMs: Math.round(gap),
        before: recent.slice(-6).map((r) => `${Math.round(r.at - T0)}:${r.text}`),
      });
    }
    if (now - windowStart >= 1000) {
      // Only while the user is working: a quiet page has nothing to report.
      if (now - lastInput < 1500) {
        log("perf", {
          fps: Math.round((frames * 1000) / (now - windowStart)),
          maxGapMs: Math.round(maxGap),
          ...scene(),
        });
      }
      frames = 0;
      maxGap = 0;
      windowStart = now;
    }
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);

  // --- the project
  let known = "";
  useStore.subscribe((s) => {
    const now = `${s.doc?.project.blocks.length}/${s.doc?.project.wires.length}/${s.doc?.path}`;
    if (now !== known) {
      known = now;
      log("project", {
        blocks: s.doc?.project.blocks.length,
        wires: s.doc?.project.wires.length,
        groups: s.doc?.project.groups.length,
        path: s.doc?.path,
      });
    }
  });

  window.addEventListener("beforeunload", flush);
}
