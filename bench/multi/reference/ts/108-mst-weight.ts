export interface Edge {
  u: number;
  v: number;
  w: number;
}

export function mst_weight(n: number, edges: Edge[]): number | null {
  const parent = Array.from({ length: n }, (_, i) => i);
  const find = (x: number): number => {
    while (parent[x] !== x) {
      parent[x] = parent[parent[x]];
      x = parent[x];
    }
    return x;
  };
  let total = 0;
  let parts = n;
  for (const e of [...edges].sort((a, b) => a.w - b.w)) {
    const a = find(e.u);
    const b = find(e.v);
    if (a !== b) {
      parent[a] = b;
      total += e.w;
      parts--;
    }
  }
  return parts > 1 ? null : total;
}
