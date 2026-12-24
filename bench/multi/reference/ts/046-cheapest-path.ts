import assert from "node:assert";

export interface Edge {
  from: number;
  to: number;
  cost: number;
}

export interface Route {
  cost: number;
  path: number[];
}

type Label = { cost: number; edges: number; path: number[] };

function better(a: Label, b: Label): boolean {
  if (a.cost !== b.cost) return a.cost < b.cost;
  if (a.edges !== b.edges) return a.edges < b.edges;
  for (let i = 0; i < a.path.length; i++) {
    if (a.path[i] !== b.path[i]) return a.path[i] < b.path[i];
  }
  return false;
}

export function cheapest_path(n: number, edges: Edge[], start: number, goal: number): Route | null {
  assert(n > 0);
  assert(start >= 0 && start < n);
  assert(goal >= 0 && goal < n);
  for (const e of edges) assert(e.from >= 0 && e.from < n && e.to >= 0 && e.to < n && e.cost >= 0);

  const out: Edge[][] = Array.from({ length: n }, () => []);
  for (const e of edges) out[e.from].push(e);
  const best: (Label | null)[] = new Array(n).fill(null);
  const done: boolean[] = new Array(n).fill(false);
  best[start] = { cost: 0, edges: 0, path: [start] };
  for (;;) {
    let u = -1;
    for (let v = 0; v < n; v++) {
      if (!done[v] && best[v] && (u < 0 || better(best[v]!, best[u]!))) u = v;
    }
    if (u < 0) break;
    done[u] = true;
    if (u === goal) break;
    const lu = best[u]!;
    for (const e of out[u]) {
      if (done[e.to]) continue;
      const cand = { cost: lu.cost + e.cost, edges: lu.edges + 1, path: [...lu.path, e.to] };
      if (!best[e.to] || better(cand, best[e.to]!)) best[e.to] = cand;
    }
  }
  const g = best[goal];
  return g ? { cost: g.cost, path: g.path } : null;
}
