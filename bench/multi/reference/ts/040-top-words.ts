export function top_words(text: string, k: number): string[] {
  if (k <= 0) return [];
  const counts = new Map<string, number>();
  for (const w of text.toLowerCase().split(/[^a-z]+/)) {
    if (w !== "") counts.set(w, (counts.get(w) ?? 0) + 1);
  }
  return [...counts.entries()]
    .sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1))
    .slice(0, k)
    .map(([w]) => w);
}
