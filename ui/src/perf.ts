// Opt-in measurements of the edit loop: IPC time, payload size, time until the next paint, and
// React render time per area. Off by default and free when off.
//
// In the devtools console: `voltarisPerf.enable()` (reloads), work in the app, then
// `voltarisPerf.report()`; `voltarisPerf.reset()` starts over, `voltarisPerf.disable()` stops.

import { readText, remove, writeText } from "./localStore";
import { summarize, type Summary } from "./stats";

const KEY = "voltaris.perf";

function readFlag(): boolean {
  return readText(KEY) === "1";
}

export const perfEnabled = readFlag();

/** Samples in milliseconds (or kilobytes for sizes), by series name. */
const samples = new Map<string, number[]>();

function record(series: string, value: number) {
  let list = samples.get(series);
  if (!list) samples.set(series, list = []);
  list.push(value);
}

const nextPaint = () =>
  new Promise<void>((resolve) =>
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()))
  );

/**
 * Runs an IPC call and its state update, and records how long the call took, how big the answer
 * was and when the result was on screen. Without measurements it just runs them.
 */
export async function traced<T>(
  name: string,
  call: () => Promise<T>,
  apply: (value: T) => void,
): Promise<T> {
  if (!perfEnabled) {
    const value = await call();
    apply(value);
    return value;
  }
  const start = performance.now();
  const value = await call();
  const answered = performance.now();
  apply(value);
  await nextPaint();
  const painted = performance.now();
  record(`${name}: ipc ms`, answered - start);
  record(`${name}: render+paint ms`, painted - answered);
  record(`${name}: total ms`, painted - start);
  record(`${name}: payload KB`, JSON.stringify(value).length / 1024);
  return value;
}

/** `onRender` of a React `<Profiler>`: render time per area and phase. */
export function onRender(id: string, phase: string, actualDuration: number) {
  record(`render ${id} (${phase}) ms`, actualDuration);
}

declare global {
  interface Window {
    voltarisPerf?: {
      enable: () => void;
      disable: () => void;
      reset: () => void;
      report: () => Summary[];
    };
  }
}

if (typeof window !== "undefined") {
  window.voltarisPerf = {
    enable: () => {
      writeText(KEY, "1");
      location.reload();
    },
    disable: () => {
      remove(KEY);
      location.reload();
    },
    reset: () => samples.clear(),
    report: () => {
      if (!perfEnabled) {
        console.warn("voltarisPerf is off: voltarisPerf.enable()");
      }
      const rows = summarize(samples);
      console.table(rows);
      return rows;
    },
  };
}
