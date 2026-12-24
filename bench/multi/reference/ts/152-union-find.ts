import assert from "node:assert";

function find(parent: number[], x: number): number {
  let root = x;
  while (parent[root] !== root) root = parent[root];
  while (parent[x] !== root) {
    const next = parent[x];
    parent[x] = root;
    x = next;
  }
  return root;
}

const ARITY = new Map<string, number>([["union", 2], ["same", 2], ["size", 1], ["count", 0]]);

export function run_sets(n: number, commands: string[]): string[] {
  const parent = Array.from({ length: n }, (_, i) => i);
  const size = new Array<number>(n).fill(1);
  let sets = n;
  const out: string[] = [];
  commands.forEach((line, idx) => {
    const ln = idx + 1;
    const w = line.split(" ");
    const arity = ARITY.get(w[0]);
    if (arity === undefined || w.length !== arity + 1) throw new Error(`line ${ln}: bad command`);
    const args: number[] = [];
    for (const a of w.slice(1)) {
      if (a.length < 1 || a.length > 9 || ![...a].every((ch) => ch >= "0" && ch <= "9")) {
        throw new Error(`line ${ln}: bad number`);
      }
      const v = Number(a);
      if (v >= n) throw new Error(`line ${ln}: out of range`);
      args.push(v);
    }
    if (w[0] === "union") {
      let a = find(parent, args[0]), b = find(parent, args[1]);
      if (a !== b) {
        if (size[a] < size[b]) [a, b] = [b, a];
        parent[b] = a;
        size[a] += size[b];
        sets--;
      }
    } else if (w[0] === "same") {
      out.push(find(parent, args[0]) === find(parent, args[1]) ? "yes" : "no");
    } else if (w[0] === "size") {
      out.push(String(size[find(parent, args[0])]));
    } else {
      out.push(String(sets));
    }
  });
  return out;
}

export function groups(n: number, pairs: number[][]): number[][] {
  assert(n >= 0);
  for (const p of pairs) assert(p.length === 2 && p[0] >= 0 && p[0] < n && p[1] >= 0 && p[1] < n);
  const parent = Array.from({ length: n }, (_, i) => i);
  for (const [a, b] of pairs) {
    const ra = find(parent, a), rb = find(parent, b);
    if (ra !== rb) parent[Math.max(ra, rb)] = Math.min(ra, rb);
  }
  const byRoot = new Map<number, number[]>();
  const out: number[][] = [];
  for (let v = 0; v < n; v++) {
    const r = find(parent, v);
    let g = byRoot.get(r);
    if (g === undefined) {
      g = [];
      byRoot.set(r, g);
      out.push(g);
    }
    g.push(v);
  }
  return out;
}
