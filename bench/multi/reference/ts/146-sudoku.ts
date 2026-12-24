import assert from "node:assert";

export function candidates(rows: string[], r: number, c: number): string {
  assert(rows.length === 9 && rows.every((x) => x.length === 9 && [...x].every((ch) => "123456789.".includes(ch))));
  assert(r >= 0 && r < 9 && c >= 0 && c < 9);
  if (rows[r][c] !== ".") return "";
  const used = new Set<string>();
  for (let k = 0; k < 9; k++) { used.add(rows[r][k]); used.add(rows[k][c]); }
  const br = r - (r % 3), bc = c - (c % 3);
  for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) used.add(rows[br + i][bc + j]);
  return [..."123456789"].filter((d) => !used.has(d)).join("");
}

export function solve_sudoku(rows: string[]): string[] {
  if (rows.length !== 9 || rows.some((x) => x.length !== 9)) throw new Error("bad shape");
  if (rows.some((x) => [...x].some((ch) => !"123456789.".includes(ch)))) throw new Error("bad character");
  const g = rows.map((x) => [...x].map((ch) => (ch === "." ? 0 : Number(ch))));
  // bit masks of used digits
  const rowU = new Array<number>(9).fill(0), colU = new Array<number>(9).fill(0), boxU = new Array<number>(9).fill(0);
  const box = (r: number, c: number) => Math.floor(r / 3) * 3 + Math.floor(c / 3);
  const empty: number[][] = [];
  for (let r = 0; r < 9; r++) {
    for (let c = 0; c < 9; c++) {
      const d = g[r][c];
      if (d === 0) { empty.push([r, c]); continue; }
      const bit = 1 << d, b = box(r, c);
      if ((rowU[r] | colU[c] | boxU[b]) & bit) throw new Error("invalid puzzle");
      rowU[r] |= bit; colU[c] |= bit; boxU[b] |= bit;
    }
  }
  let k = 0;
  while (k >= 0 && k < empty.length) {
    const [r, c] = empty[k];
    const b = box(r, c);
    let d = g[r][c];
    if (d) {
      const bit = 1 << d;
      rowU[r] &= ~bit; colU[c] &= ~bit; boxU[b] &= ~bit;
    }
    const used = rowU[r] | colU[c] | boxU[b];
    d++;
    while (d <= 9 && used & (1 << d)) d++;
    if (d <= 9) {
      g[r][c] = d;
      const bit = 1 << d;
      rowU[r] |= bit; colU[c] |= bit; boxU[b] |= bit;
      k++;
    } else {
      g[r][c] = 0;
      k--;
    }
  }
  if (k < 0) throw new Error("no solution");
  return g.map((row) => row.join(""));
}
