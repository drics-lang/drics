function firstWhere(xs: number[], ok: (x: number) => boolean): number {
  let lo = 0;
  let hi = xs.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (ok(xs[mid])) hi = mid;
    else lo = mid + 1;
  }
  return lo;
}

export function count_in_range(xs: number[], lo: number, hi: number): number {
  if (lo > hi) return 0;
  return firstWhere(xs, (x) => x > hi) - firstWhere(xs, (x) => x >= lo);
}
