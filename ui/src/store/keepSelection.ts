// Which selected runs are still there after the list of runs changed.

/** The run and timeline ids that are still in `runs`; the selections of the ones gone are void. */
export function keepSelection(
  runs: { id: string }[],
  selectedRun: string | null,
  selectedTimeline: string | null,
): { run: string | null; timeline: string | null } {
  const has = (id: string | null) => id !== null && runs.some((r) => r.id === id);
  return {
    run: has(selectedRun) ? selectedRun : null,
    timeline: has(selectedTimeline) ? selectedTimeline : null,
  };
}
