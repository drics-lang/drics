export function most_common_word(text: string): string | null {
  const counts = new Map<string, number>();
  for (const w of text.split(" ")) {
    if (w === "") continue;
    const k = w.toLowerCase();
    counts.set(k, (counts.get(k) ?? 0) + 1);
  }
  let best: string | null = null;
  let bestCount = 0;
  for (const [w, c] of counts) {
    if (c > bestCount) {
      best = w;
      bestCount = c;
    }
  }
  return best;
}
