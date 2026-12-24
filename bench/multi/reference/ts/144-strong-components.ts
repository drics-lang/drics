import assert from "node:assert";

function check(n: number, edges: number[][]): void {
  assert(n >= 0);
  for (const e of edges) assert(e.length === 2 && e[0] >= 0 && e[0] < n && e[1] >= 0 && e[1] < n);
}

interface Ordered {
  members: number[][];
  order: number[];
  out: Set<number>[];
}

function analyse(n: number, edges: number[][]): Ordered {
  const adj: number[][] = Array.from({ length: n }, () => []);
  for (const [u, v] of edges) adj[u].push(v);
  const index = new Array<number>(n).fill(-1), low = new Array<number>(n).fill(0);
  const on = new Array<boolean>(n).fill(false), comp = new Array<number>(n).fill(-1);
  const stack: number[] = [];
  let counter = 0, k = 0;
  for (let root = 0; root < n; root++) {
    if (index[root] !== -1) continue;
    const work: number[][] = [[root, 0]];
    index[root] = low[root] = counter++;
    stack.push(root); on[root] = true;
    while (work.length > 0) {
      const top = work[work.length - 1];
      const u = top[0];
      if (top[1] < adj[u].length) {
        const v = adj[u][top[1]++];
        if (index[v] === -1) {
          index[v] = low[v] = counter++;
          stack.push(v); on[v] = true;
          work.push([v, 0]);
        } else if (on[v]) low[u] = Math.min(low[u], index[v]);
      } else {
        work.pop();
        if (work.length > 0) {
          const p = work[work.length - 1][0];
          low[p] = Math.min(low[p], low[u]);
        }
        if (low[u] === index[u]) {
          for (;;) {
            const w = stack.pop()!;
            on[w] = false;
            comp[w] = k;
            if (w === u) break;
          }
          k++;
        }
      }
    }
  }
  const members: number[][] = Array.from({ length: k }, () => []);
  for (let v = 0; v < n; v++) members[comp[v]].push(v);
  const out: Set<number>[] = Array.from({ length: k }, () => new Set<number>());
  const indeg = new Array<number>(k).fill(0);
  for (const [u, v] of edges) {
    const a = comp[u], b = comp[v];
    if (a !== b && !out[a].has(b)) { out[a].add(b); indeg[b]++; }
  }
  // ready components keyed by their smallest vertex; a simple heap over smallest vertex
  const heap: number[] = [];
  const key = (c: number) => members[c][0];
  const push = (c: number) => {
    heap.push(c);
    let i = heap.length - 1;
    while (i > 0) {
      const p = (i - 1) >> 1;
      if (key(heap[p]) <= key(heap[i])) break;
      [heap[p], heap[i]] = [heap[i], heap[p]];
      i = p;
    }
  };
  const pop = (): number => {
    const top = heap[0];
    const last = heap.pop()!;
    if (heap.length > 0) {
      heap[0] = last;
      let i = 0;
      for (;;) {
        const l = 2 * i + 1, r = l + 1;
        let m = i;
        if (l < heap.length && key(heap[l]) < key(heap[m])) m = l;
        if (r < heap.length && key(heap[r]) < key(heap[m])) m = r;
        if (m === i) break;
        [heap[m], heap[i]] = [heap[i], heap[m]];
        i = m;
      }
    }
    return top;
  };
  for (let c = 0; c < k; c++) if (indeg[c] === 0) push(c);
  const order: number[] = [];
  while (heap.length > 0) {
    const c = pop();
    order.push(c);
    for (const d of out[c]) if (--indeg[d] === 0) push(d);
  }
  return { members, order, out };
}

export function strong_components(n: number, edges: number[][]): number[][] {
  check(n, edges);
  const { members, order } = analyse(n, edges);
  return order.map((c) => members[c]);
}

export function component_links(n: number, edges: number[][]): number[][] {
  check(n, edges);
  const { order, out } = analyse(n, edges);
  const pos = new Array<number>(order.length);
  order.forEach((c, i) => { pos[c] = i; });
  const links: number[][] = [];
  out.forEach((s, a) => { for (const b of s) links.push([pos[a], pos[b]]); });
  links.sort((x, y) => x[0] - y[0] || x[1] - y[1]);
  return links;
}
