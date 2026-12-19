/** `YYYY-MM-DD_HH-MM` in local time: the name of the folder of a report. */
export function bugStamp(at: Date): string {
  const two = (n: number) => String(n).padStart(2, "0");
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}` +
    `_${two(at.getHours())}-${two(at.getMinutes())}`;
}
