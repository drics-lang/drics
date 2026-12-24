export function fixed_point(f: (a: number) => number, start: number, limit: number): number | null {
  let v = start;
  for (let i = 0; i < limit; i++) {
    const w = f(v);
    if (w === v) return v;
    v = w;
  }
  return null;
}
