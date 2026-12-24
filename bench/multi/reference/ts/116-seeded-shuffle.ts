import assert from "node:assert";

export function seeded_shuffle(items: string[], seed: number): string[] {
  assert(seed >= 1 && seed < 2147483647);
  const xs = items.slice();
  let state = seed;
  for (let i = xs.length - 1; i >= 1; i--) {
    state = (state * 48271) % 2147483647;
    const j = state % (i + 1);
    [xs[i], xs[j]] = [xs[j], xs[i]];
  }
  return xs;
}
