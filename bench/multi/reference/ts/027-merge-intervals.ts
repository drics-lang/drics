export interface Interval {
  lo: number;
  hi: number;
}

export function merge_intervals(xs: Interval[]): Interval[] {
  const sorted = [...xs].sort((a, b) => a.lo - b.lo);
  const out: Interval[] = [];
  for (const iv of sorted) {
    const last = out[out.length - 1];
    if (last && iv.lo <= last.hi) last.hi = Math.max(last.hi, iv.hi);
    else out.push({ lo: iv.lo, hi: iv.hi });
  }
  return out;
}
