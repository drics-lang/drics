export function sort_ints(xs: number[]): number[] {
  if (xs.length <= 1) return [...xs];
  const mid = Math.floor(xs.length / 2);
  const a = sort_ints(xs.slice(0, mid));
  const b = sort_ints(xs.slice(mid));
  const out: number[] = [];
  let i = 0, j = 0;
  while (i < a.length && j < b.length) out.push(a[i] <= b[j] ? a[i++] : b[j++]);
  return out.concat(a.slice(i), b.slice(j));
}
