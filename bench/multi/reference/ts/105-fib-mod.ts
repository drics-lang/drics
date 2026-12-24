const M = 999983;

// 2x2 matrix powers of [[1, 1], [1, 0]]; every product stays below 2^40.
function mul(x: number[], y: number[]): number[] {
  return [
    (x[0] * y[0] + x[1] * y[2]) % M,
    (x[0] * y[1] + x[1] * y[3]) % M,
    (x[2] * y[0] + x[3] * y[2]) % M,
    (x[2] * y[1] + x[3] * y[3]) % M,
  ];
}

export function fib_mod(n: number): number {
  let res = [1, 0, 0, 1];
  let base = [1, 1, 1, 0];
  let e = n;
  while (e > 0) {
    if (e % 2 === 1) res = mul(res, base);
    base = mul(base, base);
    e = Math.floor(e / 2);
  }
  return res[1];
}
