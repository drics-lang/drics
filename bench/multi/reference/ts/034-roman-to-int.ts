const VALUES: Record<string, number> = { I: 1, V: 5, X: 10, L: 50, C: 100, D: 500, M: 1000 };

export function roman_to_int(s: string): number {
  if (s === "") throw new Error("empty numeral");
  const chars = [...s];
  for (const c of chars) {
    if (!(c in VALUES)) throw new Error(`invalid character: ${c}`);
  }
  let total = 0;
  chars.forEach((c, i) => {
    const v = VALUES[c];
    total += i + 1 < chars.length && v < VALUES[chars[i + 1]] ? -v : v;
  });
  return total;
}
