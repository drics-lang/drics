import { randomInt } from "node:crypto";

export function pick_sample(items: number[], k: number): number[] {
  if (k < 0) throw new Error("bad k");
  if (k > items.length) throw new Error("not enough items");
  const pool = items.slice();
  // A partial Fisher-Yates shuffle: the first k positions are a uniform sample.
  for (let i = 0; i < k; i++) {
    const j = randomInt(i, pool.length);
    [pool[i], pool[j]] = [pool[j], pool[i]];
  }
  return pool.slice(0, k).sort((a, b) => a - b);
}
