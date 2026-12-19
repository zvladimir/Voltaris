// A measurement of how the canvas keeps up: it pans and zooms the schematic by itself and times
// the frames. The agent starts it through the MCP server (`ui_benchmark`), the numbers go to
// `voltaris-ui.log` as `bench` lines, so that "the window is slow" can be answered with figures.

/** Statistics of frame times (milliseconds). */
export function frameStats(times: number[]) {
  if (times.length === 0) return { frames: 0, fps: 0, p95: 0, worst: 0 };
  const sorted = [...times].sort((a, b) => a - b);
  const mean = times.reduce((a, b) => a + b, 0) / times.length;
  return {
    frames: times.length,
    fps: Math.round(1000 / mean),
    p95: Math.round(sorted[Math.floor(sorted.length * 0.95)] * 10) / 10,
    worst: Math.round(sorted[sorted.length - 1] * 10) / 10,
  };
}

/** Calls `step(i)` once per animation frame, `count` times, and returns every frame's length. */
export function runFrames(
  count: number,
  step: (i: number) => void,
): Promise<number[]> {
  return new Promise((resolve) => {
    const times: number[] = [];
    let last = performance.now();
    let i = 0;
    const tick = () => {
      const now = performance.now();
      times.push(now - last);
      last = now;
      if (i >= count) return resolve(times.slice(1));
      step(i++);
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
}
