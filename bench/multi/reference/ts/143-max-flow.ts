import assert from "node:assert";

function flow(n: number, edges: number[][], source: number, sink: number): [number, boolean[]] {
  assert(n >= 2 && source >= 0 && source < n && sink >= 0 && sink < n && source !== sink);
  for (const e of edges) assert(e.length === 3 && e[0] >= 0 && e[0] < n && e[1] >= 0 && e[1] < n && e[2] >= 0);
  const to: number[] = [], cap: number[] = [];
  const adj: number[][] = Array.from({ length: n }, () => []);
  for (const [u, v, c] of edges) {
    if (u === v) continue;
    adj[u].push(to.length); to.push(v); cap.push(c);
    adj[v].push(to.length); to.push(u); cap.push(0);
  }
  let total = 0;
  for (;;) {
    const prev = new Array<number>(n).fill(-1);
    const seen = new Array<boolean>(n).fill(false);
    seen[source] = true;
    const q = [source];
    for (let h = 0; h < q.length && !seen[sink]; h++) {
      const u = q[h];
      for (const e of adj[u]) {
        if (cap[e] > 0 && !seen[to[e]]) {
          seen[to[e]] = true;
          prev[to[e]] = e;
          q.push(to[e]);
        }
      }
    }
    if (!seen[sink]) return [total, seen];
    let f = Infinity;
    for (let v = sink; v !== source; v = to[prev[v] ^ 1]) f = Math.min(f, cap[prev[v]]);
    for (let v = sink; v !== source; v = to[prev[v] ^ 1]) {
      cap[prev[v]] -= f;
      cap[prev[v] ^ 1] += f;
    }
    total += f;
  }
}

export function max_flow(n: number, edges: number[][], source: number, sink: number): number {
  return flow(n, edges, source, sink)[0];
}

export function min_cut(n: number, edges: number[][], source: number, sink: number): number[] {
  const seen = flow(n, edges, source, sink)[1];
  const out: number[] = [];
  for (let v = 0; v < n; v++) if (seen[v]) out.push(v);
  return out;
}
