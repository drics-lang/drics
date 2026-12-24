import assert from "node:assert";

export function count_queens(n: number): number {
  assert(0 <= n && n <= 8);
  const cols = new Set<number>(), d1 = new Set<number>(), d2 = new Set<number>();
  const place = (row: number): number => {
    if (row === n) return 1;
    let count = 0;
    for (let c = 0; c < n; c++) {
      if (cols.has(c) || d1.has(row + c) || d2.has(row - c)) continue;
      cols.add(c); d1.add(row + c); d2.add(row - c);
      count += place(row + 1);
      cols.delete(c); d1.delete(row + c); d2.delete(row - c);
    }
    return count;
  };
  return place(0);
}
