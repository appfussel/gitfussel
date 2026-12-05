/** `Today 10:22`, `Yesterday 10:22` or `02.12.26, 16:07` in the user's locale. */
export function formatLogTime(ms: number | null | undefined): string {
  if (!ms) return "";
  const d = new Date(ms);
  const time = d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  const day = new Date();
  if (d.toDateString() === day.toDateString()) return `Today ${time}`;
  day.setDate(day.getDate() - 1);
  if (d.toDateString() === day.toDateString()) return `Yesterday ${time}`;
  return `${d.toLocaleDateString(undefined, { day: "2-digit", month: "2-digit", year: "2-digit" })}, ${time}`;
}
