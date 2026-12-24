import assert from "node:assert";

export interface Repeat {
  start: number;
  period: number;
}

function check(rule: number, cells: string): void {
  assert(rule >= 0 && rule <= 255 && cells.length > 0 && [...cells].every((c) => c === "#" || c === "."));
}

function step(rule: number, cells: string): string {
  const n = cells.length;
  let out = "";
  for (let i = 0; i < n; i++) {
    const k = 4 * (cells[(i + n - 1) % n] === "#" ? 1 : 0) + 2 * (cells[i] === "#" ? 1 : 0) +
      (cells[(i + 1) % n] === "#" ? 1 : 0);
    out += (rule >> k) & 1 ? "#" : ".";
  }
  return out;
}

export function next_row(rule: number, cells: string): string {
  check(rule, cells);
  return step(rule, cells);
}

export function find_repeat(rule: number, cells: string): Repeat {
  check(rule, cells);
  const seen = new Map<string, number>();
  let g = 0, row = cells;
  while (!seen.has(row)) {
    seen.set(row, g);
    row = step(rule, row);
    g++;
  }
  const first = seen.get(row)!;
  return { start: first, period: g - first };
}
