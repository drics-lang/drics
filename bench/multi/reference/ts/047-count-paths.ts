const MOD = 1000000007;

export function count_paths(n: number, step: (k: number) => number[]): number {
  const memo = new Map<number, number>([[0, 1]]);
  function ways(k: number): number {
    const known = memo.get(k);
    if (known !== undefined) return known;
    let sum = 0;
    for (const j of step(k)) {
      if (j < 0 || j >= k) throw new Error(`bad step from ${k} to ${j}`);
      sum = (sum + ways(j)) % MOD;
    }
    memo.set(k, sum);
    return sum;
  }
  return ways(n);
}
