export type Weekday = "Monday" | "Tuesday" | "Wednesday" | "Thursday" | "Friday" | "Saturday" | "Sunday";

const isLeap = (y: number): boolean => (y % 4 === 0 && y % 100 !== 0) || y % 400 === 0;

export function day_of_week(date: string): Weekday {
  if (date.length !== 10) throw new Error("bad format");
  for (let i = 0; i < 10; i++) {
    const c = date[i];
    const ok = i === 4 || i === 7 ? c === "-" : c >= "0" && c <= "9";
    if (!ok) throw new Error("bad format");
  }
  const y = Number(date.slice(0, 4)), m = Number(date.slice(5, 7)), d = Number(date.slice(8, 10));
  if (y < 1583) throw new Error("bad year");
  if (m < 1 || m > 12) throw new Error("bad month");
  const lens = [31, isLeap(y) ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
  if (d < 1 || d > lens[m - 1]) throw new Error("bad day");
  // Days from 0001-01-01 (proleptic Gregorian, a Monday) to the date.
  const py = y - 1;
  let days = py * 365 + Math.floor(py / 4) - Math.floor(py / 100) + Math.floor(py / 400);
  for (let k = 0; k < m - 1; k++) days += lens[k];
  days += d - 1;
  const names: Weekday[] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
  return names[days % 7];
}
