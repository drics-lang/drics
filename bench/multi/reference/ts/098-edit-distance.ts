export function edit_distance(a: string, b: string): number {
  const xs = Array.from(a);
  const ys = Array.from(b);
  let prev = Array.from({ length: ys.length + 1 }, (_, j) => j);
  for (let i = 0; i < xs.length; i++) {
    const cur = [i + 1];
    for (let j = 0; j < ys.length; j++) {
      cur.push(Math.min(prev[j + 1] + 1, cur[j] + 1, prev[j] + (xs[i] === ys[j] ? 0 : 1)));
    }
    prev = cur;
  }
  return prev[ys.length];
}
