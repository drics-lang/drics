export function char_histogram(text: string): Map<string, number> {
  const counts = new Map<string, number>();
  for (let c of text) {
    if (c === " " || c === "\n") continue;
    if (c >= "A" && c <= "Z") c = c.toLowerCase();
    counts.set(c, (counts.get(c) ?? 0) + 1);
  }
  return counts;
}
