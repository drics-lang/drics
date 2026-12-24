export interface Route {
  cost: number;
  moves: string;
}

class MinHeap {
  a: number[][] = [];
  less(x: number[], y: number[]): boolean {
    for (let i = 0; i < x.length; i++) if (x[i] !== y[i]) return x[i] < y[i];
    return false;
  }
  push(v: number[]): void {
    const a = this.a;
    a.push(v);
    let i = a.length - 1;
    while (i > 0) {
      const p = (i - 1) >> 1;
      if (!this.less(a[i], a[p])) break;
      [a[i], a[p]] = [a[p], a[i]];
      i = p;
    }
  }
  pop(): number[] {
    const a = this.a;
    const top = a[0];
    const last = a.pop()!;
    if (a.length > 0) {
      a[0] = last;
      let i = 0;
      for (;;) {
        const l = 2 * i + 1, r = l + 1;
        let m = i;
        if (l < a.length && this.less(a[l], a[m])) m = l;
        if (r < a.length && this.less(a[r], a[m])) m = r;
        if (m === i) break;
        [a[i], a[m]] = [a[m], a[i]];
        i = m;
      }
    }
    return top;
  }
  get size(): number { return this.a.length; }
}

function check(grid: string[]): void {
  const w = grid.length > 0 ? grid[0].length : 0;
  for (const row of grid) if (row.length !== w) throw new Error("ragged grid");
  let s = 0, g = 0;
  grid.forEach((row, r) => {
    for (let c = 0; c < row.length; c++) {
      const ch = row[c];
      if (ch === "S") s++;
      else if (ch === "G") g++;
      else if (!(ch === "#" || (ch >= "1" && ch <= "9"))) throw new Error(`bad cell at ${r},${c}`);
    }
  });
  if (s !== 1) throw new Error("need one S");
  if (g !== 1) throw new Error("need one G");
}

function cost(ch: string): number {
  return ch === "S" || ch === "G" ? 1 : Number(ch);
}

function find(grid: string[], ch: string): [number, number] {
  for (let r = 0; r < grid.length; r++) {
    const c = grid[r].indexOf(ch);
    if (c >= 0) return [r, c];
  }
  return [-1, -1];
}

export function route_costs(grid: string[]): number[][] {
  check(grid);
  const h = grid.length, w = grid[0].length;
  const dist = grid.map(() => new Array<number>(w).fill(-1));
  const [gr, gc] = find(grid, "G");
  dist[gr][gc] = 0;
  const pq = new MinHeap();
  pq.push([0, gr, gc]);
  while (pq.size > 0) {
    const [d, r, c] = pq.pop();
    if (d > dist[r][c]) continue;
    const nd = d + cost(grid[r][c]);
    for (const [dr, dc] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
      const rr = r + dr, cc = c + dc;
      if (rr < 0 || rr >= h || cc < 0 || cc >= w || grid[rr][cc] === "#") continue;
      if (dist[rr][cc] === -1 || nd < dist[rr][cc]) {
        dist[rr][cc] = nd;
        pq.push([nd, rr, cc]);
      }
    }
  }
  return dist;
}

export function cheapest_route(grid: string[]): Route {
  const dist = route_costs(grid);
  const h = grid.length, w = grid[0].length;
  let [r, c] = find(grid, "S");
  if (dist[r][c] < 0) throw new Error("no route");
  const total = dist[r][c];
  let moves = "";
  const dirs: [string, number, number][] = [["D", 1, 0], ["L", 0, -1], ["R", 0, 1], ["U", -1, 0]];
  while (grid[r][c] !== "G") {
    for (const [m, dr, dc] of dirs) {
      const rr = r + dr, cc = c + dc;
      if (rr >= 0 && rr < h && cc >= 0 && cc < w && dist[rr][cc] >= 0 &&
          cost(grid[rr][cc]) + dist[rr][cc] === dist[r][c]) {
        moves += m;
        r = rr;
        c = cc;
        break;
      }
    }
  }
  return { cost: total, moves };
}
