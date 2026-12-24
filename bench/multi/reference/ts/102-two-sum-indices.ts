export interface Pair {
  left: number;
  right: number;
}

export function two_sum(xs: number[], target: number): Pair | null {
  const first = new Map<number, number>();
  for (let j = 0; j < xs.length; j++) {
    const i = first.get(target - xs[j]);
    if (i !== undefined) return { left: i, right: j };
    if (!first.has(xs[j])) first.set(xs[j], j);
  }
  return null;
}
