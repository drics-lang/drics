export function running_apply(xs: number[], f: (a: number, b: number) => number): number[] {
  const out: number[] = [];
  for (const x of xs) out.push(out.length === 0 ? x : f(out[out.length - 1], x));
  return out;
}
