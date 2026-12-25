export function weighted_choice(items: string[], weights: number[]): string {
  if (items.length !== weights.length) throw new Error("length mismatch");
  if (items.length === 0) throw new Error("no items");
  const neg = weights.findIndex((w) => w < 0);
  if (neg >= 0) throw new Error(`negative weight at ${neg}`);
  const total = weights.reduce((a, b) => a + b, 0);
  if (total === 0) throw new Error("zero total");
  let r = Math.floor(Math.random() * total);
  for (let i = 0; i < items.length; i++) {
    if (r < weights[i]) return items[i];
    r -= weights[i];
  }
  throw new Error("unreachable");
}
