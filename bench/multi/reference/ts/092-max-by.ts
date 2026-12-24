export function max_by(words: string[], key: (a: string) => number): string | null {
  let best: string | null = null;
  let bestKey = 0;
  for (const w of words) {
    const k = key(w);
    if (best === null || k > bestKey) {
      best = w;
      bestKey = k;
    }
  }
  return best;
}
