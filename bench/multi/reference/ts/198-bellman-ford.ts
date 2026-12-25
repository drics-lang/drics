export interface Edge {
  src: number;
  dst: number;
  cost: number;
}

export function shortest_paths(n: number, edges: Edge[], source: number): (number | null)[] {
  if (source < 0 || source >= n) throw new Error("bad source");
  edges.forEach((e, i) => {
    if (e.src < 0 || e.src >= n || e.dst < 0 || e.dst >= n) throw new Error(`bad edge ${i}`);
  });
  const dist: (number | null)[] = new Array(n).fill(null);
  dist[source] = 0;
  for (let r = 1; r < n; r++) {
    let changed = false;
    for (const e of edges) {
      const du = dist[e.src];
      if (du === null) continue;
      const dv = dist[e.dst];
      if (dv === null || du + e.cost < dv) {
        dist[e.dst] = du + e.cost;
        changed = true;
      }
    }
    if (!changed) break;
  }
  for (const e of edges) {
    const du = dist[e.src], dv = dist[e.dst];
    if (du !== null && dv !== null && du + e.cost < dv) throw new Error("negative cycle");
  }
  return dist;
}
