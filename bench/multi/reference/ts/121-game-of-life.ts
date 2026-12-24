import assert from "node:assert";

export function life(grid: string[], steps: number): string[] {
  assert(steps >= 0);
  let g = grid.map((row) => Array.from(row, (c) => c === "#"));
  const h = g.length;
  for (let s = 0; s < steps; s++) {
    const old = g;
    g = old.map((row, r) =>
      row.map((alive, c) => {
        let n = 0;
        for (let dr = -1; dr <= 1; dr++) {
          for (let dc = -1; dc <= 1; dc++) {
            const rr = r + dr;
            const cc = c + dc;
            if ((dr || dc) && rr >= 0 && rr < h && cc >= 0 && cc < row.length && old[rr][cc]) n++;
          }
        }
        return n === 3 || (alive && n === 2);
      }),
    );
  }
  return g.map((row) => row.map((b) => (b ? "#" : ".")).join(""));
}
