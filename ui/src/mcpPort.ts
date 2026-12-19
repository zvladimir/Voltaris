/** The port field: whole numbers from 1024 to 65535. */
export function validPort(text: string): number | null {
  if (!/^\d{4,5}$/.test(text)) return null;
  const n = Number(text);
  return n >= 1024 && n <= 65535 ? n : null;
}
