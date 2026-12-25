export type Query =
  | { kind: "Add"; index: number; delta: number }
  | { kind: "Assign"; index: number; value: number }
  | { kind: "RangeSum"; lo: number; hi: number };

export function run_queries(n: number, queries: Query[]): number[] {
  const tree = new Array<number>(n + 1).fill(0);
  const vals = new Array<number>(n).fill(0);
  const ok = (i: number) => i >= 0 && i < n;
  const pref = (i: number) => {
    let s = 0;
    for (; i > 0; i -= i & -i) s += tree[i];
    return s;
  };
  const out: number[] = [];
  queries.forEach((q, k) => {
    if (q.kind === "RangeSum") {
      if (!ok(q.lo) || !ok(q.hi)) throw new Error(`bad index at ${k}`);
      if (q.lo > q.hi) throw new Error(`bad range at ${k}`);
      out.push(pref(q.hi + 1) - pref(q.lo));
      return;
    }
    if (!ok(q.index)) throw new Error(`bad index at ${k}`);
    const d = q.kind === "Add" ? q.delta : q.value - vals[q.index];
    vals[q.index] += d;
    for (let i = q.index + 1; i <= n; i += i & -i) tree[i] += d;
  });
  return out;
}
